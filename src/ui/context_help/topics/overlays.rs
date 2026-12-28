//! Context-help topic content (static map pins, guide items, keys and details).

use crate::ui::context_help::*;

pub(crate) static CONFIRM_BLOCKS: &[HelpBlock] = &[
    b(0.00, 0.00, 1.00, 0.16, "CONFIRM HEADER + ?", Tone::Header),
    b(
        0.00,
        0.20,
        1.00,
        0.44,
        "QUESTION / CONSEQUENCE",
        Tone::Panel,
    ),
    b(
        0.00,
        0.70,
        1.00,
        0.20,
        "YES/NO OR SAVE/DISCARD/CANCEL",
        Tone::Accent,
    ),
];
pub(crate) static CONFIRM_ITEMS: &[HelpItem] = &[
    i("Header / `?`", "Title of the confirmation; `?` or F1 opens this help while keeping the question open underneath."),
    i("Message", "Read the consequence: discarding unsaved changes, overwriting a file, deleting a sample, or replacing instruments."),
    i("Buttons", "Yes/Enter/Y confirms; No/Esc/N/Backspace cancels. Unsaved-close prompt: S saves and closes, D discards and closes, Esc/Cancel stays."),
];
pub(crate) static CONFIRM_KEYS: &[HelpKey] = &[
    k("Enter / Y", "Confirm action"),
    k("Esc / N", "Cancel action"),
    k("S / D", "Close prompt: save / discard"),
    k("?", "Open this help"),
];

pub(crate) static PROMPT_BLOCKS: &[HelpBlock] = &[
    b(0.00, 0.00, 1.00, 0.16, "PROMPT HEADER + ?", Tone::Header),
    b(
        0.00,
        0.20,
        1.00,
        0.24,
        "TEXT INPUT FIELD + CURSOR",
        Tone::Accent,
    ),
    b(0.00, 0.48, 1.00, 0.16, "COUNT / MAX / HELP", Tone::Panel),
    b(
        0.00,
        0.70,
        1.00,
        0.20,
        "OK [Enter] / CANCEL [Esc]",
        Tone::Header,
    ),
];
pub(crate) static PROMPT_ITEMS: &[HelpItem] = &[
    i("Header", "Names what is being renamed (module, instrument, sample, author/tracker); `?` opens this help."),
    i("Input", "Type characters; Backspace deletes; Space inserts a space; yellow cursor marks the next position."),
    i("Counter / help", "Shows current length / maximum characters and what the field stores (XM 20 chars, .loomtrak full text)."),
    i("Buttons", "OK/Enter commits the new name and closes; Cancel/Esc discards and keeps the old value."),
];
pub(crate) static PROMPT_KEYS: &[HelpKey] = &[
    k("Type", "Enter new text"),
    k("Backspace", "Delete last character"),
    k("Enter", "Commit and close"),
    k("Esc", "Cancel without change"),
    k("?", "Open this help"),
];

pub(crate) static MASTER_FX_BLOCKS: &[HelpBlock] = &[
    b(
        0.00,
        0.00,
        1.00,
        0.14,
        "MASTER FX HEADER / BYPASS / ?",
        Tone::Header,
    ),
    b(
        0.00,
        0.18,
        1.00,
        0.14,
        "PRESETS: OFF..ACID SPACE",
        Tone::Accent,
    ),
    b(0.00, 0.36, 0.32, 0.50, "1 DRIVE / CRUSH", Tone::Panel),
    b(0.34, 0.36, 0.32, 0.50, "2 PING-PONG DELAY", Tone::Panel),
    b(0.68, 0.36, 0.32, 0.50, "3 STEREO REVERB", Tone::Panel),
];
pub(crate) static MASTER_FX_ITEMS: &[HelpItem] = &[
    i("Master FX bypass", "Header FX ON/OFF (or B) bypasses the entire rack cleanly. Ctrl+Shift+E opens it anywhere. Left/Right selects any of the 12 knobs; L arms MIDI learn (the next CC binds), U clears its mapping; learned CCs also work with the dialog closed."),
    i("Presets", "Six one-click presets (OFF, TAPE WARM, DUB ECHO, DARK HALL, CRUNCH BUS, ACID SPACE). [ and ] cycle presets."),
    i("Drive / Crush (1)", "Asymmetric saturation, bit depth (4-16 b), sample-rate hold (1-16x), and post-drive tone filter."),
    i("Ping-Pong Delay (2)", "Tempo-synced (S toggles SYNC/FREE) stereo ping-pong delay with feedback, damping tone and wet/dry mix."),
    i("Stereo Reverb (3)", "Schroeder/Moorer stereo reverb with room size, damping, pre-delay and mix. Tails ring naturally on stop."),
];
pub(crate) static MASTER_FX_KEYS: &[HelpKey] = &[
    k("Ctrl+Shift+E", "Open Master FX anywhere"),
    k("B / M", "Toggle master bypass"),
    k("1 / 2 / 3", "Toggle Drive/Delay/Reverb"),
    k("S", "Toggle delay SYNC/FREE"),
    k("[ / ]", "Previous / next preset"),
    k("Space / Esc", "Play/pause / close"),
    k("Drag / Wheel", "Turn rotary knobs"),
    k("Left / Right", "Select knob"),
    k("L / U", "MIDI learn / clear mapping"),
];

pub(crate) static ROUTING_BLOCKS: &[HelpBlock] = &[
    b(
        0.00,
        0.00,
        1.00,
        0.12,
        "ROUTING HEADER + TABS",
        Tone::Header,
    ),
    b(0.00, 0.14, 0.31, 0.70, "CHANNELS", Tone::Panel),
    b(0.33, 0.14, 0.31, 0.70, "BUSES", Tone::Panel),
    b(0.66, 0.14, 0.34, 0.70, "AUTOMATION / MACROS", Tone::Panel),
];
pub(crate) static ROUTING_ITEMS: &[HelpItem] = &[
    i("Header / tabs", "CHANNELS, BUSES, AUTOMATION and MACROS switch with 1-4, Tab or by clicking a tab; Esc closes (or cancels MIDI learn). All edits are live and undoable."),
    i("Channels", "Six rotary knobs per channel: SEND A (Delay bus), SEND B (Reverb bus) 0-100%, low-pass FILTER (OPEN = bypass), and sidechain DUCK source/depth/release. Drag vertically or wheel; Up/Down+Left/Right also edit."),
    i("Buses", "Shared wet-only Delay and Reverb sends: enable, SYNC/FREE time with division or ms, feedback, tone, reverb size/damp/pre-delay and return level. Returns join the master before Master FX and the limiter."),
    i("Automation / Macros", "Automation lanes (Volume, Pan, Filter, PWM) interpolate points over absolute song rows and hold first/last values. Eight macros write Master FX knobs, sends, filters, bus returns or duck depth; L learns a MIDI CC for the selected macro, U clears it."),
];
pub(crate) static ROUTING_KEYS: &[HelpKey] = &[
    k("1-4 / Tab", "Switch routing tab"),
    k("Up/Down", "Select knob / field / macro"),
    k("Left/Right", "Adjust value (Shift bigger)"),
    k("PgUp/PgDn", "Channel / lane; B swaps bus"),
    k("N / Ins / Del", "New lane / add / delete point"),
    k("T / [ ]", "Macro target kind / index"),
    k("L / U", "MIDI learn / clear mapping"),
    k("Esc", "Close routing"),
];

pub(crate) static MESSAGE_BLOCKS: &[HelpBlock] = &[
    b(0.00, 0.00, 1.00, 0.16, "MESSAGE HEADER + ?", Tone::Header),
    b(
        0.00,
        0.20,
        1.00,
        0.44,
        "MESSAGE / CONVERSION NOTES",
        Tone::Panel,
    ),
    b(0.00, 0.70, 1.00, 0.20, "OK [Enter/Space/Esc]", Tone::Accent),
];
pub(crate) static MESSAGE_ITEMS: &[HelpItem] = &[
    i("Header", "Title of the information or error message; `?` or F1 opens this help without dismissing it."),
    i("Message body", "Explains a result, save/export detail, conversion warning or error. Red text marks errors; wrapped lines read in order."),
    i("OK button", "Enter, Space or Esc closes the message; clicking OK works too. Read warnings before continuing."),
];
pub(crate) static MESSAGE_KEYS: &[HelpKey] = &[
    k("Enter/Space/Esc", "Close message"),
    k("?", "Open this help"),
];

// ---------------------------------------------------------------------------
// Topic lookup
// ---------------------------------------------------------------------------

pub(crate) static FILE_OPEN_SUMMARY: &str = "Pick an XM, MOD, S3M, IT, SID or .loomtrak file to load. S3M/IT/SID are converted on load and save as XM. Folders open with Enter or click; unsaved changes are confirmed first.";
pub(crate) static FILE_SAVE_SUMMARY: &str = "Save the song as standard FastTracker II XM 1.04. Enter a filename; saving over an existing file asks for confirmation.";
pub(crate) static FILE_PROJECT_SUMMARY: &str = "Save a native .loomtrak project containing the XM data plus the non-destructive Song Arranger matrix.";
pub(crate) static FILE_WAV_SUMMARY: &str = "Choose the destination filename for a 44.1 kHz 16-bit stereo WAV mixdown. Rendering runs on a background thread with progress.";
pub(crate) static FILE_PATTERN_WAV_SUMMARY: &str = "Export only the currently selected pattern/order slot as a 44.1 kHz stereo WAV once, using the live master, faders, mute and solo; other orders and arranger lanes are ignored.";
pub(crate) static FILE_MOD_SUMMARY: &str = "Choose the destination filename for a 4-channel ProTracker MOD export. Conversion limits and warnings are reported afterwards.";
pub(crate) static FILE_IMPORT_SUMMARY: &str = "Pick one or more WAV, MP3 or FLAC files to import into the selected instrument as new samples, or as new instruments from Add Instrument. Ctrl/Shift-click or Space marks files, Ctrl+A marks all, and GROUP IMPORTED (G) puts imported new instruments in a sidebar group. WAV supports 8/16/24/32-bit PCM and float; stereo files import as stereo.";

pub(crate) static FILE_MIDI_SUMMARY: &str = "Choose the destination .mid filename for a Standard MIDI File type 1 export. The scope (song, pattern or selection) was chosen in the Export MIDI dialog.";

pub(crate) static MIDI_BLOCKS: &[HelpBlock] = &[
    b(
        0.00,
        0.00,
        1.00,
        0.10,
        "MIDI EXPORT HEADER + ?",
        Tone::Header,
    ),
    b(0.00, 0.12, 1.00, 0.08, "SCOPE BUTTONS", Tone::Accent),
    b(
        0.00,
        0.23,
        1.00,
        0.25,
        "SCOPE DETAILS + CHANNEL FILTER",
        Tone::Panel,
    ),
    b(0.00, 0.51, 1.00, 0.19, "FORMAT NOTES", Tone::Panel),
    b(0.00, 0.78, 1.00, 0.20, "EXPORT / CANCEL", Tone::Header),
];
pub(crate) static MIDI_ITEMS: &[HelpItem] = &[
    i("Header", "Shows the MIDI export scope dialog; `?` or F1 opens this help."),
    i("Scope buttons", "SONG exports the full order list, PATTERN the current pattern, SELECTION the selected block. Click or press S/P/L; Left/Right cycles."),
    i("Scope details + channel filter", "Shows the chosen range and CURRENT CHANNEL ONLY (C). Selection scope uses only the selected channels and compacts rows to start at row 0."),
    i("Format notes", "SMF type 1, 96 PPQ, tempo from BPM, markers per order, note delay EDx, volume CC7, pan 8xx to CC10 and Program = instrument-1."),
    i("Footer actions", "EXPORT opens the destination file browser for a .mid filename; CANCEL or Esc closes without writing."),
];
pub(crate) static MIDI_KEYS: &[HelpKey] = &[
    k("S / P / L", "Pick song, pattern or block"),
    k("Left / Right", "Cycle scope"),
    k("C", "Toggle current channel only"),
    k("Enter", "Choose MIDI destination file"),
    k("Esc", "Cancel MIDI export"),
];

pub(crate) static ANALYSIS_BLOCKS: &[HelpBlock] = &[
    b(
        0.00,
        0.00,
        1.00,
        0.10,
        "MIX ANALYSIS HEADER + ?",
        Tone::Header,
    ),
    b(0.00, 0.11, 1.00, 0.08, "REPORT TABS", Tone::Accent),
    b(
        0.00,
        0.21,
        1.00,
        0.56,
        "METRICS + FEEDBACK REPORT",
        Tone::Panel,
    ),
    b(0.00, 0.80, 1.00, 0.08, "SCROLLBAR", Tone::Sidebar),
    b(
        0.00,
        0.88,
        1.00,
        0.10,
        "FOOTER / REFRESH / CLOSE",
        Tone::Header,
    ),
];
pub(crate) static ANALYSIS_ITEMS: &[HelpItem] = &[
    i("Header", "MIX ANALYSIS opens from the ORDERS screen ANALYZE button or Ctrl+Shift+A; `?` or F1 opens this help."),
    i("Report tabs", "MIX, SPECTRUM, MASKING, CLIPPING, STEMS and ARRANGE. Click a tab or use Left/Right, Tab, or 1-6."),
    i("Report pane", "Deterministic offline render using the current mixer and limiter snapshot; shows metrics, per-channel or per-order detail and feedback warnings with suggestions."),
    i("Scrollbar", "Long reports scroll with Up/Down, PgUp/PgDn, Home/End or the mouse wheel; the footer shows the visible line range."),
    i("Footer / refresh / close", "R recomputes the current tab after changing the song or mixer; CLOSE or Esc returns to the screen. Analysis never edits the song or undo history."),
];
pub(crate) static ANALYSIS_KEYS: &[HelpKey] = &[
    k("Left / Right", "Previous / next report tab"),
    k("1-6 / Tab", "Jump to analysis tab"),
    k("R", "Recompute current tab"),
    k("Up / Down", "Scroll one report line"),
    k("PgUp / PgDn", "Scroll one report page"),
    k("Home / End", "Top / bottom of report"),
    k("Esc / Enter", "Close mix analysis"),
];
