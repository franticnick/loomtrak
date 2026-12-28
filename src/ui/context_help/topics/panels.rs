//! Context-help topic content (static map pins, guide items, keys and details).

use crate::ui::context_help::*;

pub(crate) static FILE_BLOCKS: &[HelpBlock] = &[
    b(0.00, 0.00, 1.00, 0.12, "MODAL HEADER + ?", Tone::Header),
    b(0.00, 0.14, 1.00, 0.10, "CURRENT DIRECTORY", Tone::Accent),
    b(0.00, 0.26, 0.90, 0.40, "FILE LIST + SCROLLBAR", Tone::Panel),
    b(0.00, 0.68, 0.75, 0.11, "FILENAME FIELD", Tone::Panel),
    b(0.00, 0.81, 1.00, 0.08, "HINT / ERROR", Tone::Panel),
    b(
        0.00,
        0.90,
        1.00,
        0.10,
        "UP / CONFIRM / CANCEL",
        Tone::Accent,
    ),
];
pub(crate) static FILE_ITEMS: &[HelpItem] = &[
    i("Header", "Title tells you the mode (open, save, export, import). `?` or F1 opens this help; F1/Esc closes help only."),
    i("Current directory", "Shows the folder being browsed. Up button or Backspace moves to the parent directory."),
    i("File list", "Directories show [DIR]; xm/mod/s3m/it/sid/loomtrak or audio files by mode. Click or use arrows/PgUp/PgDn; scrollbar drags."),
    i("Filename field", "Save/export modes: press Tab to focus, type the filename; Tab returns to the list; existing files ask to overwrite."),
    i("Hint / error", "Contextual instructions or validation error. Check the target folder and filename extension."),
    i("Footer buttons", "Up goes to parent; Load Song (F9) switches a save/export dialog to Open mode in place; confirm button (Open/Import/Save/Export) or Enter executes; Cancel or Esc closes."),
];
pub(crate) static FILE_KEYS: &[HelpKey] = &[
    k("Enter", "Confirm selected file / name"),
    k("Esc", "Cancel dialog"),
    k("F9 / Load", "Switch to loading a song"),
    k("Up / Down", "Move selection / focus"),
    k("PgUp / PgDn", "Page file list"),
    k("Home / End", "First / last entry"),
    k("Backspace", "Parent folder / delete char"),
    k("Tab", "Switch list / filename"),
    k("Click / wheel", "Select / scroll files"),
];

pub(crate) static FX_BLOCKS: &[HelpBlock] = &[
    b(0.00, 0.00, 1.00, 0.11, "FX ASSIST HEADER + ?", Tone::Header),
    b(0.00, 0.13, 0.36, 0.67, "EFFECT CATALOG", Tone::Panel),
    b(0.38, 0.13, 0.62, 0.17, "EFFECT INFO + CELL", Tone::Panel),
    b(0.38, 0.31, 0.62, 0.33, "SLIDERS / -+ / CHIPS", Tone::Accent),
    b(0.38, 0.65, 0.62, 0.15, "PRESETS + RESULT", Tone::Panel),
    b(
        0.00,
        0.82,
        1.00,
        0.18,
        "APPLY / +NEXT / CLEAR / CLOSE",
        Tone::Header,
    ),
];
pub(crate) static FX_ITEMS: &[HelpItem] = &[
    i("Header", "Shows target pattern, row and channel; `?` or F1 opens this help without changing the cell."),
    i("Effect catalog", "All 40 effects (38 XM + SID Y/Z) by category. Selected item yellow; Up/Down/PgUp/PgDn/Home/End or click."),
    i("Effect info / cell", "Effect code, name, category, description and the exact hex byte that will be written to the cell."),
    i("Controls", "Tab selects a parameter; Left/Right, -/+, sliders, wheel and fraction chips (keys 1-5) set it; RESULT updates live."),
    i("Presets & result", "Quick presets for common effects. RESULT explains the parameter in plain language; TARGET confirms destination."),
    i("Footer actions", "Enter/APPLY writes and closes; Shift+Enter/APPLY+NEXT writes and advances one row; CLEAR FX empties; Esc cancels."),
];
pub(crate) static FX_KEYS: &[HelpKey] = &[
    k("Enter", "Apply and close"),
    k("Shift+Enter", "Apply and next row"),
    k("Up / Down", "Choose effect"),
    k("Tab", "Next parameter"),
    k("Left / Right", "Adjust parameter"),
    k("1-5", "Quick fraction values"),
    k("Wheel", "Adjust active control"),
    k("Esc", "Cancel without writing"),
];

pub(crate) static TOOLS_BLOCKS: &[HelpBlock] = &[
    b(
        0.00,
        0.00,
        1.00,
        0.12,
        "PATTERN TOOLS HEADER + ?",
        Tone::Header,
    ),
    b(0.00, 0.14, 0.32, 0.68, "TOOL LIST", Tone::Panel),
    b(0.34, 0.14, 0.66, 0.50, "TOOL INFO + PARAMS", Tone::Panel),
    b(0.34, 0.65, 0.66, 0.12, "SELECTION REQUIRED", Tone::Accent),
    b(0.00, 0.80, 1.00, 0.20, "APPLY / CLOSE", Tone::Header),
];
pub(crate) static TOOLS_ITEMS: &[HelpItem] = &[
    i("Header", "Shows the selected block size (rows x channels) or NO SELECTION; `?` or F1 opens this help."),
    i("Tool list", "Fill Down, Reverse, Fade, Echo, Log Interp, Humanize and Groove. Click or Up/Down/PgUp/PgDn/Home/End to choose."),
    i("Tool detail", "Description, selection bounds and parameters (end row, echo, humanize velocity/timing/pan/seed, groove swing/accent/ghost)."),
    i("Selection required", "Every tool operates on a Pattern block selection: close help, Esc, then Shift+Arrows in Pattern."),
    i("Footer actions", "APPLY/Enter runs on the selection (undo with Ctrl+Z); CLOSE/Esc cancels; Tab selects params, Left/Right adjusts."),
];
pub(crate) static TOOLS_KEYS: &[HelpKey] = &[
    k("Up / Down", "Choose tool"),
    k("Tab", "Next parameter"),
    k("Left / Right", "Adjust parameter"),
    k("Enter", "Apply to selection"),
    k("Esc", "Close without applying"),
];

pub(crate) static LAB_BLOCKS: &[HelpBlock] = &[
    b(
        0.00,
        0.00,
        1.00,
        0.10,
        "SOUND LAB CONTEXT + ?",
        Tone::Header,
    ),
    b(
        0.00,
        0.12,
        0.26,
        0.72,
        "GROUPED PRESET BROWSER",
        Tone::Panel,
    ),
    b(
        0.28,
        0.12,
        0.72,
        0.22,
        "MODEL TABS + WAVEFORM/STATUS",
        Tone::Panel,
    ),
    b(
        0.28,
        0.35,
        0.72,
        0.07,
        "NEW / EDIT TARGET + MIDI PREVIEW",
        Tone::Accent,
    ),
    b(
        0.28,
        0.43,
        0.72,
        0.39,
        "GROUPED PARAMETER CONTROLS",
        Tone::Panel,
    ),
    b(
        0.00,
        0.83,
        1.00,
        0.11,
        "PREVIEW / CREATE / APPLY / SAVE AS NEW",
        Tone::Header,
    ),
];
pub(crate) static LAB_ITEMS: &[HelpItem] = &[
    i("Header", "Context title shows NEW INSTRUMENT -> Ixx, ADD LAYER, EDIT Ixx / Sxx, EDIT Ixx / SID or AUDIO LAYER; ?/F1 opens help."),
    i("Preset list", "Type-filtered browser: 74 built-in presets (Synth 14, Drum 14, FX 12, SID 24, LOOM3 10) plus your custom presets (green with *). Click or Up/Down selects and previews; wheel/scrollbar scrolls; edits lock the engine."),
    i("Model tabs + preview", "SYNTH/DRUM/FX/SID/LOOM3 tabs start an INIT draft for new sounds; INIT [I] resets current engine, Shift+R rerolls noise. Preview shows waveform, length, LOOP/ONE-SHOT, SID LIVE or LOOM3 LIVE."),
    i("Target + MIDI preview", "Spells out NEW INSTRUMENT, ADD GENERATED LAYER, EDIT Ixx/Sxx, EDIT Ixx/SID, EDIT Ixx/LOOM3 or read-only AUDIO LAYER. Z-M/Q-U piano keys play notes at the current octave (Shift+Up/Down changes it); Space/MIDI/Launchkey also audition."),
    i("Parameters", "All 5 engines use rotary knob faceplates: drag vertically or scroll wheel on any knob; Tab/Left/Right/[-/+] also work (Shift = 5x). LOOM3 updates live preview while turning knobs and exposes 15 rotary parameters (filter, envelope, glide, tracking, pulse width, sub and pre-drive)."),
    i("Footer actions", "SAVE PRESET [P] names and saves the current sound to the user preset list; Enter=Create Instrument in new mode or Apply in edit mode; Shift+Enter=Save as New; Ctrl+Enter=Add Layer; audio view offers Sample Editor / New Instrument / Add Sample; Esc closes."),
];
pub(crate) static LAB_KEYS: &[HelpKey] = &[
    k("Up / Down", "Prev/next preset (Shift=octave)"),
    k("Tab", "Next parameter"),
    k("Left / Right", "Adjust (Shift = 5x)"),
    k("Space / keys", "Preview / play notes"),
    k("Enter", "Create / Apply"),
    k("Shift+Enter", "Save as new"),
    k("Ctrl+Enter", "Add as layer"),
    k("I / P / Shift+R", "INIT / save / reseed"),
    k("Esc", "Close Sound Lab"),
];
pub(crate) static LAB_SUMMARY: &str = "Instrument designer: rotary-knob faceplates for Synth, Drum, FX, live ChipTune/SID and live Loom3 acid bass (74 built-in + custom presets). Create/save sounds and edit existing recipes in place.";

pub(crate) static WAV_BLOCKS: &[HelpBlock] = &[
    b(
        0.00,
        0.00,
        1.00,
        0.12,
        "EXPORT WAV HEADER + ?",
        Tone::Header,
    ),
    b(0.00, 0.14, 1.00, 0.18, "FILE + STATUS", Tone::Panel),
    b(0.00, 0.34, 1.00, 0.18, "SEGMENTED PROGRESS", Tone::Accent),
    b(
        0.00,
        0.54,
        1.00,
        0.25,
        "DETAIL + MIXDOWN NOTES",
        Tone::Panel,
    ),
    b(0.00, 0.82, 1.00, 0.15, "CANCEL EXPORT / Esc", Tone::Header),
];
pub(crate) static WAV_ITEMS: &[HelpItem] = &[
    i("Header", "EXPORTING WAV title and `?` help; Esc also cancels the render when help is closed."),
    i("File + status", "Destination filename and phase: offline 44.1 kHz mixdown, extended/looped render, or Cancelling."),
    i("Progress bar", "36 segments fill as frames render; extended mode switches on if a looping song passes the estimate."),
    i("Detail + notes", "Percent, rendered vs estimated seconds (or 600 s safety cap). Export captures current master, faders, mute and solo."),
    i("Cancel", "CANCEL EXPORT/Esc stops safely: any existing destination file is untouched and temporary .part files are removed."),
];
pub(crate) static WAV_KEYS: &[HelpKey] = &[
    k("Esc", "Cancel export"),
    k("Click cancel", "Stop rendering safely"),
    k("F11", "Start another export later"),
];

pub(crate) static SONG_LIST_BLOCKS: &[HelpBlock] = &[
    b(
        0.00,
        0.00,
        1.00,
        0.08,
        "SONG / FOLDER HEADER + ?",
        Tone::Header,
    ),
    b(0.00, 0.07, 1.00, 0.07, "FOLDER + POSITION", Tone::Accent),
    b(0.00, 0.16, 1.00, 0.11, "SONG ACTIONS", Tone::Accent),
    b(
        0.00,
        0.29,
        1.00,
        0.60,
        "SONG LIST (click = open)",
        Tone::Panel,
    ),
    b(0.00, 0.90, 1.00, 0.08, "INFO / CLOSE", Tone::Header),
];
pub(crate) static SONG_LIST_ITEMS: &[HelpItem] = &[
    i("Header", "Song actions + folder picker; opened by clicking the top-bar title (or F1 here); ? opens this help."),
    i("Folder + position", "Current or last folder, row range and supported modules/projects; unsaved songs still list the last folder."),
    i("Song actions", "OPEN... (O) browses any song; IMPORT SID (D) imports a C64 .sid file; NEW SONG (N), SAVE (S), SAVE AS XM (A), SAVE PROJECT (P), EXPORT WAV / MOD / PAT WAV."),
    i("Song list", "Sorted like the file browser; * marks the loaded song. Click a row or Enter opens it; keeps playing if music was playing."),
    i("Footer actions", "INFO (I) opens Song Info for the loaded song; CLOSE (Esc) dismisses; arrows/PgUp/PgDn/Home/End move selection."),
];
pub(crate) static SONG_LIST_KEYS: &[HelpKey] = &[
    k("Up / Down", "Move selection"),
    k("PgUp / PgDn", "Page through songs"),
    k("Enter / click", "Open selected song"),
    k("O / D / N / S", "Open / Import SID / New / Save"),
    k("A / P", "Save As XM / Project"),
    k("W / M / T", "WAV / MOD / Pat WAV"),
    k("I", "Song Info of loaded song"),
    k("Esc", "Close list"),
];
pub(crate) static SONG_LIST_SUMMARY: &str = "Song actions (open, import SID, new, save, save as, project, export) plus a folder picker for switching songs. Opening a song asks before discarding unsaved changes and keeps playing if music is playing.";

pub(crate) static IMPORT_NOTES_BLOCKS: &[HelpBlock] = &[
    b(
        0.00,
        0.00,
        1.00,
        0.12,
        "IMPORT NOTES HEADER + ?",
        Tone::Header,
    ),
    b(0.00, 0.14, 1.00, 0.68, "CONVERSION NOTES LIST", Tone::Panel),
    b(0.00, 0.84, 1.00, 0.12, "SCROLL / CLOSE", Tone::Header),
];
pub(crate) static IMPORT_NOTES_ITEMS: &[HelpItem] = &[
    i("Header", "Why some S3M/IT/SID features were changed or dropped while converting the module to XM."),
    i("Notes list", "Each line is one lossy conversion recorded by the loader (effects, envelopes, panning, channels, samples). Up/Down/PgUp/PgDn/wheel scroll."),
    i("Footer", "Esc, Enter, Space or CLOSE dismisses. Notes also print via loomtrak info FILE."),
];
pub(crate) static IMPORT_NOTES_KEYS: &[HelpKey] = &[
    k("Up / Down", "Scroll one line"),
    k("PgUp / PgDn", "Scroll one page"),
    k("Home / End", "First / last page"),
    k("Esc / Enter", "Close notes"),
];
pub(crate) static IMPORT_NOTES_SUMMARY: &str = "Lists the lossy conversions recorded when the current S3M, IT or SID module was imported, so you know what changed before editing or saving as XM.";

pub(crate) static LANE_BLOCKS: &[HelpBlock] = &[
    b(
        0.00,
        0.00,
        1.00,
        0.12,
        "LANE SOURCE HEADER + ?",
        Tone::Header,
    ),
    b(0.00, 0.14, 1.00, 0.13, "CURRENT LANE", Tone::Accent),
    b(
        0.00,
        0.29,
        1.00,
        0.52,
        "PRIMARY / OFF / PATTERNS",
        Tone::Panel,
    ),
    b(
        0.00,
        0.83,
        1.00,
        0.11,
        "ENTER CHOOSE / ESC CANCEL",
        Tone::Header,
    ),
];
pub(crate) static LANE_ITEMS: &[HelpItem] = &[
    i("Header", "Shows which song slot and channel lane is being edited; `?` or F1 opens help."),
    i("Current lane", "Your current source for this cell: PRIMARY (slot's main pattern), OFF (silence), or a borrowed Pxx pattern."),
    i("Source list", "PRIMARY, OFF, then every pattern with row/event counts. Click or arrows/PgUp/PgDn/Home/End; scrollbar drags."),
    i("Footer", "Enter or click chooses the highlighted source and closes; Esc or CANCEL closes without changing. XM/MOD flatten lanes."),
];
pub(crate) static LANE_KEYS: &[HelpKey] = &[
    k("Up / Down", "Move selection"),
    k("PgUp / PgDn", "Page list"),
    k("Home / End", "First / last choice"),
    k("Enter / click", "Choose source"),
    k("Esc", "Cancel without change"),
];
pub(crate) static LANE_SUMMARY: &str = "Pick which pattern feeds one channel lane in a song slot. Overrides are stored in .loomtrak projects; XM/MOD saves flatten them.";

pub(crate) static INFO_BLOCKS: &[HelpBlock] = &[
    b(0.00, 0.00, 1.00, 0.11, "SONG INFO HEADER + ?", Tone::Header),
    b(
        0.00,
        0.13,
        1.00,
        0.28,
        "NAME / AUTHOR / FORMAT / SOURCE / FILE",
        Tone::Panel,
    ),
    b(
        0.00,
        0.42,
        1.00,
        0.40,
        "ENGINE / TIMING / STRUCTURE / CONTENT / LENGTH",
        Tone::Panel,
    ),
    b(
        0.00,
        0.84,
        1.00,
        0.16,
        "< PREV / NEXT > / NOTES / RENAME / EDIT AUTHOR / CLOSE",
        Tone::Header,
    ),
];
pub(crate) static INFO_ITEMS: &[HelpItem] = &[
    i("Header", "SONG INFO overview and `?` help; opens with I (clicking the top-bar song title opens song actions and the folder picker)."),
    i("Identity", "Name, Author/Tracker, Format, Source path, file size/state and Folder position. XM/MOD store 20-char name and tracker fields."),
    i("Music stats", "Engine, channels/ticks/BPM, patterns used/orders/restart, instruments/samples/overrides and estimated length."),
    i("Footer actions", "Prev/Next (top-bar < > buttons, Ctrl+PgUp/PgDn) browse songs in the folder; NOTES shows S3M/IT/SID import notes; Rename Name (N), Edit Author (T), Close (Esc/Enter/Space)."),
];
pub(crate) static INFO_KEYS: &[HelpKey] = &[
    k("N", "Rename module"),
    k("T", "Edit author/tracker"),
    k("Ctrl+PgUp/PgDn", "Prev / next song in folder"),
    k("Esc/Enter/Space", "Close Song Info"),
    k("I", "Open Song Info"),
];
