//! Context-help topic content (static map pins, guide items, keys and details).

use crate::ui::context_help::*;

pub(crate) static PATTERN_BLOCKS: &[HelpBlock] = &[
    b(0.00, 0.00, 1.00, 0.11, "TOP BAR / TRANSPORT", Tone::Header),
    b(0.00, 0.11, 0.715, 0.19, "DECK: INST + MODULE", Tone::Panel),
    b(
        0.00,
        0.30,
        0.715,
        0.08,
        "TABS: F2-F4 F12 ARRANGER JAM",
        Tone::Accent,
    ),
    b(
        0.00,
        0.38,
        0.715,
        0.42,
        "ROWS x CHANNELS x COLUMNS",
        Tone::Panel,
    ),
    b(
        0.00,
        0.80,
        0.715,
        0.10,
        "PATTERN TOOLBAR + CH BAR",
        Tone::Accent,
    ),
    b(0.715, 0.11, 0.285, 0.25, "INSTRUMENTS", Tone::Sidebar),
    b(0.715, 0.36, 0.285, 0.34, "MIXER + MSTR", Tone::Sidebar),
    b(0.715, 0.70, 0.285, 0.18, "INSPECTOR", Tone::Sidebar),
    b(0.00, 0.90, 0.715, 0.10, "STATUS BAR", Tone::Status),
];
pub(crate) static PATTERN_ITEMS: &[HelpItem] = &[
    i("Top bar / transport", "F5-F8, P pause, REC; RESCAN MIDI, PAT WAV; THEME dropdown; ? F1 help; title click = song actions + folder."),
    i("Deck", "Instrument/sample, waveform, order list (+ - N P- P+ buttons); pattern, speed, BPM, global volume, engine, scope. Double-click order to jump while playing."),
    i("Tabs / PAT picker", "Editors: F2 Pattern, F3 Inst, F4 GRID, F12 Orders, ARRANGER, JAM. PAT xx v picker: +NEW/DEL, Space marks."),
    i("Pattern grid", "Rows x channels (8 visible); follow band. Amber=EDIT, red=REC. Click or move cursor Up/Down for note+FX preview; drag cells/rows for a selection (Loop?+F5 loops; PLAY SEL/right-click loops and arms Loop?); header selects track."),
    i("Toolbar & channel bar", "TOOLS, STEP, WRAP, CP, CHORD, EDIT, PLAY SEL; bar scrolls channels (REC top bar, UNDO/REDO Inspector)."),
    i("Sidebar Instruments", "All 128 slots with names/sample counts; click/wheel selects; + adds (audio/kits), - removes (confirm)."),
    i("Sidebar Mixer", "VOL/PAN/WID strips (0-200 / pan 0-255 / width 0-200), VU, M mute, S solo; MSTR + FX. AUDIO: DSP/peak/limiter."),
    i("Inspector", "Live state, selection, clipboard, follow, tools and UNDO/REDO buttons with counts."),
    i("Status bar", "Hints/messages on the left; octave, channel, instrument, edit step, EDIT/REC and copy scope on the right."),
];
pub(crate) static PATTERN_KEYS: &[HelpKey] = &[
    k("Space/Shift+Spc", "Play-pause / restart; F5-F8"),
    k("Ctrl+Space/R", "EDIT toggle / live REC"),
    k("P / Esc", "Pause-resume / stop"),
    k("Ctrl+F", "Follow ON/OFF (scroll pauses)"),
    k("Arrows / Tab", "Move cell / channel"),
    k("Ctrl+1-9/0", "Edit step rows (0 = stay)"),
    k("Shift+Arrows", "Select block / drag mouse"),
    k("Enter", "FX Assist on current cell"),
    k("Ctrl+Z / Y", "Undo / redo (Shift+Z redo)"),
];

pub(crate) static PATTERN_DETAILS: &[HelpDetail] = &[
    HelpDetail {
        body: "The top bar is global: PLAY/PTN/STOP, EDIT/REC indicators, MIDI rescan, PAT WAV, colour THEME and ? F1 are available from every editor. Clicking the song title opens the song/folder actions dialog. F1 opens help for the active tab (or dialog), and closing help returns you to the same pattern position.",
        steps: &[
            "Space plays/pauses, Shift+Space restarts the pattern from row 0; F5-F8 play song/pattern/cursor/stop.",
            "Use P or Pause to pause/resume in place.",
            "Click THEME for the theme dropdown, or press Ctrl+Shift+T to cycle palettes.",
            "Click ? F1 or press F1 for help on the current tab.",
        ],
        tip: "The status bar right side shows octave, channel, instrument, edit step and EDIT/REC mode.",
    },
    HelpDetail {
        body: "The deck summarises the selected instrument/sample, current pattern and order, speed, BPM, global volume, period engine and oscilloscope. The expanded ORDER panel uses the full right side as a compact Arranger lane grid: each line shows the order number and per-channel cells (Pxx primary, *Pxx override, OFF) with a horizontal scrollbar for wide modules. Left-click a lane cell to increase its pattern number; right-click to decrease it (undoable). Order buttons (+ - N P- P+) edit the order list; wheel steps orders; double-clicking an order while playing jumps to it (Song mode).",
        steps: &[
            "Use the deck order buttons or F12 Orders to edit the sequence.",
            "Click the engine badge (XM-LIN / PT-AMI) to switch period behaviour.",
            "Click the SCOPE box to flip the deck waveform to a mini spectrum.",
        ],
        tip: "Deck order preview and transport reflect the active pattern; editing still happens in the tabs.",
    },
    HelpDetail {
        body: "Tabs choose the active editor; the highlighted tab is what F1 explains. Keyboard shortcuts: F2 Pattern, F3 Instrument, F4 GRID (also Ctrl+Shift+B), F12 Orders, Ctrl+Shift+M Arranger, Ctrl+J Jam, Ctrl+K Visualizer and F1 help. Switching screens stops transient click/sample audition previews while active song or selection-loop playback keeps running.",
        steps: &[
            "Click a tab or use its keyboard shortcut to switch editors.",
            "Press F1 to get help for the tab you just opened.",
            "Use PgUp/PgDn or the mouse wheel inside help to browse topics.",
        ],
        tip: "A dialog open over a tab takes F1 priority for its own help; TAB HELP returns to the tab guide.",
    },
    HelpDetail {
        body: "Rows are time, columns are channels (8 visible; scroll horizontally). Space toggles play/pause; Shift+Space restarts the current pattern from row 0; Ctrl+Space toggles EDIT for step entry; REC live-records while playing. Stopped/paused: click a cell or move Up/Down to preview note+FX (only that channel, row held, auto-stops). Drag cells to select a block (edges auto-scroll), or drag row numbers to select whole lines across channels: the selection is framed with a Loop? checkbox plus down/up transpose buttons (scale steps while LOCK is on, else semitones; Shift+click transposes whole octaves); tick Loop?, then F5 or Space loop-previews selected rows/channels (row lines play all channels). Click a channel header for its track; right-click or PLAY SEL loops the selection and automatically arms Loop?. Playback follows with centered smooth scrolling and dimmed neighbouring patterns.",
        steps: &[
            "Space play/pause; Shift+Space restarts pattern from row 0; F5 plays from start; Ctrl+Space toggles EDIT; arrows/Tab move and enter notes/hex.",
            "Click or move cursor Up/Down while stopped/paused to audition note+FX; playback never interrupts.",
            "Drag cells or row numbers (whole lines, all channels), or hold Shift+arrows, to select; Delete clears it.",
            "Tick Loop? on the frame and press F5 to hear selected rows/channels looped (all channels for row lines).",
            "Right-click / PLAY SEL loops the selection and arms Loop?; click a channel header to select that track.",
            "Press Enter on a cell to open FX Assist (or Shift+Enter for FX Assist next).",
        ],
        tip: "EDIT/STEP live in the toolbar; Ctrl+F pauses or resumes playback follow.",
    },
    HelpDetail {
        body: "The toolbar groups editing commands: TOOLS (Pattern Tools), STEP (edit-step rows), WRAP (auto-advance to next pattern), CP (copy scope), CHORD + chord type, EDIT/JAZZ (Ctrl+Space), PLAY SEL and the selection size readout. REC lives in the top bar; UNDO/REDO live in the Inspector footer. The channel bar below scrolls channels and selects them; the channel cursor is shared with Orders, Arranger and GRID. For ChipTune/SID voices, effect Yxx sets pulse width and Zxx sets filter cutoff (FX Assist SID category); they are live/.loomtrak automation and bake to the patch in XM/MOD exports.",
        steps: &[
            "Click PLAY SEL to loop the selected rows/channels (arms Loop? too).",
            "Tick Loop? on the selection frame, then press F5 to loop-preview that block with other channels filtered out.",
            "Use Ctrl+1-9/0 to change edit step without opening a menu.",
            "Click the chord type (e.g. MAJOR) for a drop-up menu; Ctrl+Shift+H cycles.",
            "Use UNDO/REDO or Ctrl+Z/Ctrl+Y for any pattern edit.",
        ],
        tip: "CP sets copy scope (all / note+instrument / note only) for track copy and paste operations.",
    },
    HelpDetail {
        body: "The INSTRUMENTS sidebar lists all 128 slots with names and sample counts. Click/wheel scrolls and selects; click a row to preview, double-click to jump straight to its sound editor (Sound Lab, Sample editor, New Layer chooser, or the F3 layer hub for multi-layer instruments), right-click to rename, Shift-click a range, Ctrl-click to cherry-pick multiple rows, and press Del (with list focus) or - to remove all selected instruments after one confirmation. + adds blank/audio/Starter Kit/LOOM3/drum-kit instruments; collapsible groups organise slots (drag rows between groups or onto headers) and stay saved in .loomtrak projects.",
        steps: &[
            "Click an instrument row to select it; click again or use the Instrument tab to edit.",
            "Double-click a row or group to rename it.",
            "Press Ctrl+Up/Ctrl+Down to step instruments; use +/- to manage slots.",
            "Use Ctrl+G on a selected range to create collapsible instrument groups.",
        ],
        tip: "Sidebar instrument selection also sets which instrument new Pattern notes and GRID paint use.",
    },
    HelpDetail {
        body: "The MIXER sidebar shows per-channel faders (0-200%), VU meters, mute (M) and solo (S), plus the MSTR master strip (default 100%; boost up to 200%). The AUDIO strip shows DSP load, pre-limiter peak and limiter/clip counters and opens the Audio Monitor & Limiter dialog.",
        steps: &[
            "Drag a channel or MSTR bar to change volume, pan/balance or stereo width.",
            "Click M or S to mute or solo; click a value to reset the active strip parameter.",
            "Click VOL/PAN/WID in the header to switch what the channel rows edit.",
            "Click AUDIO for limiter status, ceiling presets and counters.",
        ],
        tip: "Mixer levels, pan and width apply to playback and GUI WAV exports.",
    },
    HelpDetail {
        body: "The INSPECTOR shows live state, pattern/channel/selection details, clipboard, playback follow, tool settings and UNDO/REDO buttons with stack counts. Short tips rotate below; it is the quickest place to verify what a shortcut or edit changed.",
        steps: &[
            "Click UNDO or REDO (or press Ctrl+Z/Ctrl+Y) and read the action label.",
            "Check the selection/clipboard lines before pasting or transforming.",
            "Use the Inspector's follow indicator to see when follow is paused.",
        ],
        tip: "Inspector state reflects the current screen and is read-only except for the undo/redo controls.",
    },
    HelpDetail {
        body: "The status bar explains context shortcuts on the left and shows active context on the right (octave, channel, instrument, edit step, EDIT/REC and copy scope). Recent action confirmations, hints and errors appear here; they fade after a few seconds.",
        steps: &[
            "Read the left hint for the current screen's mouse and key controls.",
            "Check the right side for the active octave/channel/instrument before entering notes.",
            "Watch messages after actions for errors or undo labels.",
        ],
        tip: "If a key does nothing, check that the right mode (EDIT vs REC, or dialog focus) is active in the status bar.",
    },
];

pub(crate) static INSTRUMENT_BLOCKS: &[HelpBlock] = &[
    b(
        0.00,
        0.00,
        0.715,
        0.21,
        "TOP BAR / DECK / TABS",
        Tone::Header,
    ),
    b(0.00, 0.26, 0.715, 0.04, "INSTRUMENT BAR", Tone::Accent),
    b(0.00, 0.345, 0.265, 0.21, "ENVELOPE GRAPH", Tone::Panel),
    b(0.00, 0.56, 0.265, 0.155, "ENV FIELDS + VIB", Tone::Panel),
    b(
        0.00,
        0.30,
        0.265,
        0.045,
        "MAP TAB (SAMPLE MAP)",
        Tone::Panel,
    ),
    b(0.268, 0.31, 0.21, 0.40, "LAYERS + TOOLBAR", Tone::Panel),
    b(0.48, 0.31, 0.235, 0.35, "LAYER INSPECTOR", Tone::Panel),
    b(0.00, 0.72, 0.715, 0.21, "LAYER PREVIEW", Tone::Accent),
    b(0.715, 0.00, 0.285, 0.93, "SIDEBAR", Tone::Sidebar),
    b(0.00, 0.94, 0.715, 0.06, "STATUS BAR", Tone::Status),
];
pub(crate) static INSTRUMENT_ITEMS: &[HelpItem] = &[
    i("Top bar / deck / tabs", "Tabs/deck/F1; F3 Layers; F4 GRID; double-click a layer to edit."),
    i("Instrument bar", "INS xx/80, < >, name and Rename INS; New INS, Dup INS and Starter Kit act on the instrument."),
    i("Envelope graph", "ENVELOPE tab: VOL/PAN select, ON/SUS/LOOP flags; click adds a point, drag moves, right-click deletes."),
    i("Fields & vibrato", "SUS/LPS/LPE/fadeout fields plus VIB waveform, sweep, depth, rate. PgUp/PgDn switch ENVELOPE/MAP tabs."),
    i("Sample map", "MAP tab: 96-note map, rows C-0..B-7. Click cycles layers, drag paints selected, MAP ALL maps all notes."),
    i("Layers & toolbar", "16 mixed layers (AU/SY/DR/FX/SD/L3): click preview, 2x edit. Toolbar: New (types or Record), Import, Record, Name, Dup Layer, Delete, To New INS."),
    i("Layer inspector", "Adaptive: audio VOL/FIN/PAN/REL, loop, start/len, bits + EDIT SAMPLE; generated/SID patch summary + EDIT PATCH."),
    i("Layer preview", "LMB click/drag moves playhead; Space plays/pauses; EDIT/Enter opens layer editor; piano keys audition."),
    i("Sidebar", "Instruments: click preview, Shift range, Ctrl cherry-pick, Del removes, Ctrl+G groups; +/-, drop audio."),
    i("Status bar", "Context hints and messages; right side shows instrument/sample counts and active envelope."),
];
pub(crate) static INSTRUMENT_KEYS: &[HelpKey] = &[
    k("Piano keys", "Preview selected instrument"),
    k("Click graph", "Add / drag envelope points"),
    k("Del / R-click", "Env point / remove instrument"),
    k("Shift+V / P", "Envelope Vol / Pan"),
    k("Shift+E/S/L", "Toggle ON / SUS / LOOP"),
    k("PgUp / PgDn", "Switch ENVELOPE / MAP tabs"),
    k("Ctrl+I", "Import audio"),
    k("Ctrl+Up/Down", "Prev / next instrument"),
    k("Space / Enter", "Play-pause / edit layer"),
];

pub(crate) static INSTRUMENT_DETAILS: &[HelpDetail] = &[
    HelpDetail {
        body: "Instrument shares the top bar, deck, tabs and sidebar with every editor. F1 explains the active tab or dialog; the deck shows the selected instrument/sample and transport, and the Instrument and Sample tabs flip between layer/map editing and waveform editing.",
        steps: &[
            "Select an instrument in the sidebar or with Ctrl+Up/Ctrl+Down.",
            "Use F3 Layers for layers/envelopes/maps; double-click an audio layer for waveform edits (F3 returns). F4 opens GRID.",
            "Press F1/Esc to close help and return to the same instrument state.",
        ],
        tip: "Clicking an instrument row previews it; F1 never modifies the instrument.",
    },
    HelpDetail {
        body: "The full-width instrument bar holds INS xx/80, previous/next arrows, the instrument name and Rename INS. New INS adds an instrument slot, Dup INS duplicates this instrument, and Starter Kit adds a ready-made sound as a new layer. These controls are instrument-level, separate from layer editing below.",
        steps: &[
            "Click Rename INS or press the rename shortcut to edit the instrument name.",
            "Use < > or Ctrl+Up/Down to move between instruments.",
            "Add/move instruments with New INS, Dup INS or the sidebar + button; Starter Kit opens the kit picker.",
        ],
        tip: "Instrument names persist in projects and export with XM/MOD as supported.",
    },
    HelpDetail {
        body: "The ENVELOPE tab edits the whole instrument. VOL/PAN choose which envelope the graph edits, ON enables it, SUS marks the sustain point and LOOP enables looping. Click empty graph space to add a point (up to 12), drag a point to move it, and click to select. Delete or right-click removes a point when more than two remain; the S marker identifies sustain.",
        steps: &[
            "Open ENVELOPE (click the tab or press PgUp/PgDn) and choose VOL or PAN.",
            "Toggle ON/SUS/LOOP flags as needed, then click a point or the graph.",
            "Drag points to shape time/level; press Delete or right-click to remove a selected point.",
        ],
        tip: "Envelope edits apply to the whole instrument and are undoable.",
    },
    HelpDetail {
        body: "The fields below the graph set sustain, loop start/end and fadeout, while the VIB row sets vibrato waveform, sweep, depth and rate. PTS shows the active point count. Click a numeric field and type digits; the active field is highlighted, Enter confirms and Esc cancels.",
        steps: &[
            "Click a SUS/LPS/LPE/FADE field and type a value.",
            "Choose the vibrato waveform and tune sweep, depth and rate.",
            "Switch VOL/PAN with Tab; switch ENVELOPE/MAP with PgUp/PgDn.",
        ],
        tip: "Vibrato parameters affect note playback on instruments using the XM engine.",
    },
    HelpDetail {
        body: "The MAP tab shows the 96-note sample map in rows C-0 through B-7. Click a cell to cycle its layer, drag to paint the selected layer across a range, or press MAP ALL to assign the selected layer to every note. The selected layer's cells are highlighted yellow.",
        steps: &[
            "Open the MAP tab (click it or press PgUp/PgDn).",
            "Select a layer in the layer list first, then click or drag cells.",
            "Use MAP ALL to map the selected layer across all 96 notes.",
        ],
        tip: "The map is saved in .loomtrak projects and converted to XM mappings on export.",
    },
    HelpDetail {
        body: "The LAYERS list holds up to 16 mixed sound layers per instrument (audio samples, Synth/Drum/FX generators, live SID patches and Loom3 acid bass). Click a row to select/preview; double-click to open its editor. The toolbar offers New (Synth/Drum/FX/SID/LOOM3 — or Record to capture a new layer with Slice After), Import, Record, Name, Dup Layer, Delete and To New INS. Starter Kit opens a scrolling 20-row picker: click or wheel to select/preview (Space replays), then Enter/ADD LAYER adds.",
        steps: &[
            "Click a layer row to select/preview it; double-click or press Enter to edit.",
            "Use New for Synth/Drum/FX/SID/LOOM3, Import for audio, Record for input capture, Starter Kit for kit sounds.",
            "Rename with Name, duplicate with Dup Layer, delete with Delete, or split the layer out with To New INS.",
        ],
        tip: "Deleting a layer asks for confirmation; layer actions are undoable.",
    },
    HelpDetail {
        body: "The inspector adapts to the selected layer. Audio layers show VOL/FIN/PAN/REL, LOOP mode, loop START/LEN, BITS and FRAMES with an EDIT SAMPLE button. Generated (Synth/Drum/FX), SID and LOOM3 layers summarize the model and key patch controls plus mix fields, with an EDIT PATCH button opening Sound Lab.",
        steps: &[
            "Select the layer in the list to inspect it.",
            "Click a numeric or cycle field to edit it; values clamp to tracker ranges.",
            "Use EDIT SAMPLE / EDIT PATCH (or Enter) to open the full editor.",
            "Preview with piano keys or Space to hear the result.",
        ],
        tip: "Mix fields (VOL/PAN/REL) and loop bounds belong to the selected layer.",
    },
    HelpDetail {
        body: "The layer preview strip draws the selected waveform, loop shade and yellow playhead. LMB click or drag moves the playhead (seeking live while playing, otherwise moving the paused needle). Space or PLAY toggles play/pause from the playhead. EDIT [Enter] opens the layer editor (audio -> Sample editor; generated/SID -> Sound Lab). Piano keys audition.",
        steps: &[
            "Click or drag the waveform with LMB to move the playhead.",
            "Press Space or click PLAY/PAUSE to play or pause at the playhead.",
            "Click EDIT [Enter] or double-click the layer row to open its editor.",
            "Use piano keys to audition pitches; release to stop.",
        ],
        tip: "Preview audio uses the selected instrument/sample and mixer levels; switching tabs stops it.",
    },
    HelpDetail {
        body: "The sidebar remains live while Instrument is open: INSTRUMENTS switches/previews instruments and groups, MIXER adjusts channel/master levels with mute/solo, and INSPECTOR shows instrument state and undo/redo. Drop audio files from Finder/File Explorer onto the window to add them as new instruments. Shift-click selects a range; Ctrl-click cherry-picks rows; Ctrl+G groups a contiguous selection. Press Del with the list focused or click - to remove selected instruments after one confirmation.",
        steps: &[
            "Click another instrument row to switch editing targets.",
            "Use +/-, Del (focused list) or Ctrl+G for instrument actions.",
            "Drop audio files/folders onto the window to create instruments.",
            "Adjust mixer levels or open AUDIO for limiter settings during editing.",
        ],
        tip: "Sidebar selection also determines which instrument receives new Pattern notes.",
    },
    HelpDetail {
        body: "The status bar shows keyboard/mouse hints and recent action messages; the right side reports instrument and sample counts and the active envelope. Confirmations such as sample edits or undo labels appear here.",
        steps: &[
            "Read the left hints for envelope and layer controls.",
            "Check the right side for the active instrument/sample and envelope.",
        ],
        tip: "The Inspector holds persistent state when the status message fades.",
    },
];

pub(crate) static SAMPLE_BLOCKS: &[HelpBlock] = &[
    b(
        0.00,
        0.00,
        0.715,
        0.20,
        "SAMPLE HEADER + IDENTITY",
        Tone::Header,
    ),
    b(
        0.00,
        0.21,
        0.715,
        0.31,
        "WAVEFORM + ZOOM/RULER/LANES",
        Tone::Panel,
    ),
    b(
        0.00,
        0.53,
        0.715,
        0.12,
        "INSPECTOR TABS + EDIT OPS",
        Tone::Accent,
    ),
    b(
        0.00,
        0.715,
        0.715,
        0.12,
        "LOOP/FX + PARAMS TABS",
        Tone::Panel,
    ),
    b(
        0.00,
        0.79,
        0.715,
        0.13,
        "INFO TAB: STATS + VIEW",
        Tone::Panel,
    ),
    b(0.715, 0.00, 0.285, 0.93, "SIDEBAR", Tone::Sidebar),
    b(0.00, 0.94, 0.715, 0.06, "STATUS BAR", Tone::Status),
];
pub(crate) static SAMPLE_ITEMS: &[HelpItem] = &[
    i("Sample header", "BACK [F3], PLAY/PAUSE [Space], Record, Render, Starter Kit; Name, < >, Import, New, Delete."),
    i("Waveform workspace", "Zoom toolbar (- + FIT < >), time ruler, loop/selection lanes and L/R body. Drag selects; drag loop lane; Delete clears."),
    i("Inspector tabs", "EDIT (Trim, Normalize, Reverse, Crop, Silence, Fade, Amp +/-, ClrSel, SLICE...), LOOP / FX (loop, bits, stereo M/S tools), PARAMS (fields), INFO (stats/view); PgUp/PgDn cycles."),
    i("Loop/FX & params", "Loop cycles Off/Forward/Ping-pong; LoopSel/LoopOff; Bits 8/16; Mono/Swap/To M/S/To L/R/Narrow/Widen. PARAMS edits volume, finetune, panning, relnote, loop bounds."),
    i("Info & zoom", "INFO shows frames, duration, peak/RMS/DC, correlation, loop, selection and view range. Wheel scrolls, Shift+Wheel zooms, -/+/0 and FIT, [ ] scroll."),
    i("Sidebar", "Instruments, Mixer faders/M/S/MSTR and Inspector undo/redo; live playhead, Space preview and piano audition."),
    i("Status bar", "Zoom/view changes, playhead/preview hints and edit confirmations."),
];
pub(crate) static SAMPLE_KEYS: &[HelpKey] = &[
    k("Left / Right", "Previous / next sample"),
    k("Tab", "Next sample (or field)"),
    k("Mouse drag", "Select range / drag loop lane"),
    k("Wheel", "Scroll view; Shift+Wheel zooms"),
    k("- / + / 0", "Zoom out / in / fit"),
    k("[ / ]", "Scroll zoomed waveform"),
    k("PgUp / PgDown", "Switch inspector tabs"),
    k("Space / piano", "Preview sample / audition"),
    k("Ctrl+I", "Import audio"),
];

pub(crate) static SAMPLE_DETAILS: &[HelpDetail] = &[
    HelpDetail {
        body: "The header exposes BACK [F3], PLAY/PAUSE (Space), Record, Render and Starter Kit; the identity row has Name, previous/next sample, Import, New and Delete plus format/loop info. The instrument/sample indicators update with the sidebar or Left/Right.",
        steps: &[
            "Choose a sample in the list or with Left/Right.",
            "Press Space or click PLAY/PAUSE to audition it; Space pauses at the playhead and resumes from it.",
            "Use Record/Render to capture or resample audio, or Import / New for files and generators.",
        ],
        tip: "Select an instrument first in the sidebar/instrument tab; sample actions target that instrument.",
    },
    HelpDetail {
        body: "The waveform workspace has a zoom toolbar (-, zoom label, +, FIT, <, >), a time ruler, loop and selection lanes, and the waveform body. Wheel scrolls a zoomed view, Shift+Wheel zooms, and all selection/loop drags map through the visible window.",
        steps: &[
            "Drag across the waveform body to select frames.",
            "Drag in the loop lane to set loop start/end.",
            "Zoom with +/-, 0/FIT or Shift+Wheel; scroll with [ ] or Wheel.",
            "Press Delete to clear the selection.",
        ],
        tip: "A selection restricts Normalize/Fade/Crop/Silence/Amp operations to the chosen range.",
    },
    HelpDetail {
        body: "The EDIT inspector tab holds Trim, Normalize, Reverse, Crop, Silence, Fade In/Out, Amp +/-, ClrSel and the prominent SLICE button. Slice opens a marker-preview planner with transient, beat-grid, equal and manual modes; output can be one merged instrument or an Instrument Group with optional GRID, all one undo step.",
        steps: &[
            "Select a range or leave none for the whole sample.",
            "Click an edit button or SLICE... to open the planner.",
            "Use Ctrl+Z to undo any edit; Slice also undoes its group/GRID together.",
        ],
        tip: "Slice reads the selection when present; stereo samples keep L/R pairing.",
    },
    HelpDetail {
        body: "LOOP / FX holds Loop cycle, LoopSel, LoopOff, Bits 8/16 and stereo tools Mono, Swap, To M/S, To L/R, Narrow and Widen. PARAMS holds VOL, FIN, PAN, REL, LOOP START and LOOP LENGTH numeric fields; click a field and type digits.",
        steps: &[
            "Open LOOP / FX (or press PgDn) for loop and stereo tools.",
            "Open PARAMS for numeric fields; click a field, type a value, Enter confirms.",
        ],
        tip: "M/S encodes L=Mid/R=Side; To L/R decodes it back. Stereo tools act on the whole sample.",
    },
    HelpDetail {
        body: "The INFO tab reports frame count, duration at the sample's native rate, peak/RMS/DC offset, stereo correlation, zero crossings, loop details, selection range/percentage and the current view/zoom range.",
        steps: &[
            "Check duration and peak/RMS before exporting or normalizing.",
            "Select a range to see its percentage and verify the edit target.",
        ],
        tip: "Use INFO to spot silence, clipping or DC offset before pressing Normalize.",
    },
    HelpDetail {
        body: "The sidebar stays live on Sample: INSTRUMENTS switches/previews instruments, MIXER adjusts levels and mute/solo, and INSPECTOR shows sample context and undo/redo. F1 help sits above without losing waveform selection or zoom.",
        steps: &[
            "Switch instruments from the sidebar or with Ctrl+Up/Ctrl+Down.",
            "Adjust mixer levels while previewing with Space or piano keys.",
            "Use Ctrl+Z/Ctrl+Y or Inspector buttons to undo/redo sample edits.",
        ],
        tip: "Switch inspector tabs with PgUp/PgDn or their buttons.",
    },
    HelpDetail {
        body: "The status bar shows zoom/view changes, playhead/preview hints and recent edit messages. The waveform carries the moving playhead or an edge arrow when it is outside a zoomed view; Space previews and piano keys audition.",
        steps: &[
            "Press Space to preview and watch the playhead on the waveform.",
            "Check the status line after zoom, scroll and edits for confirmation.",
        ],
        tip: "Piano keys audition the current sample while the Sample tab is active.",
    },
];

pub(crate) static ORDERS_BLOCKS: &[HelpBlock] = &[
    b(
        0.00,
        0.00,
        0.715,
        0.18,
        "TOP BAR / DECK / TABS",
        Tone::Header,
    ),
    b(0.00, 0.19, 0.32, 0.72, "PATTERN USAGE", Tone::Panel),
    b(0.34, 0.19, 0.32, 0.11, "NAME", Tone::Accent),
    b(0.34, 0.31, 0.32, 0.20, "TIMING/ENG", Tone::Panel),
    b(0.34, 0.52, 0.32, 0.12, "SONG ACTIONS", Tone::Accent),
    b(0.34, 0.65, 0.32, 0.15, "PAT + PLAY", Tone::Panel),
    b(0.34, 0.81, 0.32, 0.10, "EXPORT NOTES", Tone::Panel),
    b(0.715, 0.00, 0.285, 0.93, "SIDEBAR", Tone::Sidebar),
    b(0.00, 0.94, 0.715, 0.06, "STATUS BAR", Tone::Status),
];
pub(crate) static ORDERS_ITEMS: &[HelpItem] = &[
    i("Top bar / deck / tabs", "Transport, engine badge, tabs and deck ORDER mini-matrix; F12 opens this Song screen. Click the song title for song actions and the folder picker."),
    i("Pattern usage list", "Every pattern in the module with row/event counts and effective lane usage (xN or unused). Double-click to open in F2 PATTERN."),
    i("Name", "Song name and Rename Module button. XM/MOD store 20 chars; .loomtrak projects keep the full name."),
    i("Timing & engine", "Channels/Speed/BPM/Restart steppers; click the engine button (or top badge) to switch XM linear / PT Amiga."),
    i("Song actions", "Arranger edits lanes; New Pat adds a pattern; Info opens Song Info; MIDI, ANALYZE and ROUTE open MIDI export, Mix Analysis and Routing; Exp MOD/WAV/Pat WAV export."),
    i("Pattern + transport", "Order pattern assigns Pxx to the selected slot; Pattern rows changes by 4; Play Song/Pattern/From Cursor."),
    i("Engine & export notes", "Slot/order arranging lives in ARRANGER; MOD export: 4 ch, 31 smp, 64 rows, 8-bit; .loomtrak keeps lanes, FX & groups."),
    i("Sidebar", "Orders stay in the deck list and this F12 screen; sidebar shows Instruments, Mixer faders/M/S/MSTR and Inspector."),
    i("Status bar", "Hints and recent messages; right side shows selected order/pattern information."),
];
pub(crate) static ORDERS_KEYS: &[HelpKey] = &[
    k("Up / Down", "Select order (wraps)"),
    k("PgUp / PgDn", "Page orders"),
    k("Home / End", "First / last order"),
    k("Left / Right", "Previous / next pattern"),
    k("Insert/Delete", "Add / remove order"),
    k("Ctrl+Up/Down", "Move order earlier/later"),
    k("Space", "Play song / stop"),
    k("F5 / F6 / F7", "Song / pattern / from cursor"),
    k("Ctrl+M", "Export ProTracker MOD"),
];

pub(crate) static ORDERS_DETAILS: &[HelpDetail] = &[
    HelpDetail {
        body: "Orders shares the top bar, deck, tabs and sidebar with every screen. F12 opens this tab from anywhere; F1 explains whichever tab or dialog you are currently on. Clicking the song title opens song actions (new/open/save/project/export) and the folder picker.",
        steps: &[
            "Press F12 or click F12 ORDERS to return to this screen.",
            "Use the top tabs or keyboard shortcuts to jump to another editor.",
            "Press F1/Esc to close help and return to Orders untouched.",
        ],
        tip: "The status bar and Inspector show the selected order and pattern.",
    },
    HelpDetail {
        body: "The order list is the song sequence: each slot shows its order number, pattern number, row count and event count. * marks the selected slot and > the playing slot. Click or use arrows/PgUp/PgDn to select; double-click while playing jumps to the slot in Song mode (or loops/launches in Pattern/Jam mode).",
        steps: &[
            "Select a slot with arrows, PgUp/PgDn, Home/End or click.",
            "Double-click a slot while playing to jump to it.",
            "Press Insert to add a slot, Delete to remove, Ctrl+Up/Down to move it.",
        ],
        tip: "The order list is shared with the deck at the top of the screen and with Live Jam clips.",
    },
    HelpDetail {
        body: "The Name panel shows the song name and a Rename Module button. XM/MOD store up to 20 characters; native .loomtrak projects keep the full name. Use the module rename prompt or Song Info to edit metadata without touching the pattern data.",
        steps: &[
            "Click Rename Module (or use Song Info / the name field) to edit the song name.",
            "Press Enter to confirm or Esc to cancel the prompt.",
            "Use Song Info (I) for author/tracker and format details.",
        ],
        tip: "Renaming is undoable/recorded in status and does not alter the file until you save.",
    },
    HelpDetail {
        body: "Timing & engine controls the song header: Channels changes module channel count, Speed sets ticks per row, BPM sets tempo, Restart sets the loop-back order and Engine switches the period model (XM linear vs ProTracker Amiga). Changing channels can clamp or drop invalid GRID spans and arranger lanes; the engine choice affects playback/export timing.",
        steps: &[
            "Click the +/- steppers or press Left/Right on a selected field to adjust values.",
            "Click the engine button (or top badge) to toggle XM-LIN / PT-AMI.",
            "Check the status line for clamp warnings after changing channel count.",
        ],
        tip: "XM/MOD files load with the matching engine; switching is saved in .loomtrak projects.",
    },
    HelpDetail {
        body: "Order actions manage sequence length and export entry points: +Ord appends a slot, -Ord removes the selected slot, Up/Down reorder slots, New creates a pattern; MIDI exports song/pattern/selection; ANALYZE opens Mix Analysis; ROUTE opens channel sends, sidechain, buses, automation and macros; Exp MOD/WAV export. Each order edit is undoable; removing an order does not delete pattern data.",
        steps: &[
            "Press Insert / Ctrl+Delete for add/remove; Ctrl+Up/Down to move an order.",
            "Click New to create a fresh pattern for the selected slot.",
            "Use Exp MOD or Exp WAV for file export; use Song Info for summary details.",
        ],
        tip: "Removing orders leaves patterns in the module; you can reassign them with Order pattern.",
    },
    HelpDetail {
        body: "The pattern + transport panel assigns which Pxx pattern the selected order plays, adjusts pattern row count, and starts playback (Play Song, Play Pattern, Play From Cursor). Order pattern steppers wrap through existing patterns; Pattern rows changes the selected pattern's length in safe increments.",
        steps: &[
            "Select an order, then change Order pattern to point at another Pxx.",
            "Adjust Pattern rows to shorten/lengthen the pattern (GRID pages follow it).",
            "Use F5/F6/F7 or the transport buttons to play and stop.",
        ],
        tip: "Order pattern changes only the slot's primary pattern; Arranger lanes can override individual channels.",
    },
    HelpDetail {
        body: "Export notes explain the limits when writing ProTracker MOD or WAV: MOD uses 4 channels, 31 samples, 64-row patterns, 8-bit samples and reports unsupported effects/limits; WAV renders the live mixer to 44.1 kHz stereo. XM/MOD downmix stereo samples; XM keeps the full model.",
        steps: &[
            "Press Ctrl+M or click Exp MOD for a 4-channel MOD export.",
            "Press F11 or click Exp WAV for a WAV mixdown.",
            "Read the conversion notes/dialog warnings before confirming overwrite.",
        ],
        tip: "Arranger lane overrides are flattened on XM/MOD save; use .loomtrak projects to keep them editable.",
    },
    HelpDetail {
        body: "The sidebar stays live while Orders is open: INSTRUMENTS selects/previews sounds, MIXER adjusts per-channel and master levels with mute/solo, and INSPECTOR shows selected order/pattern context plus undo/redo. Playing audio continues while you inspect settings.",
        steps: &[
            "Click instrument rows to audition sounds or choose the editing slot.",
            "Adjust mixer faders/M/S, or click AUDIO for limiter diagnostics.",
            "Use the Inspector to confirm the selected order/pattern before edits.",
        ],
        tip: "Mixer and transport changes can be made during playback for auditioning arrangements.",
    },
    HelpDetail {
        body: "The status bar gives hints and recent messages; the right side shows selected order/pattern information. Confirmations from order edits, exports and timing changes appear here, and persistent details live in the Inspector.",
        steps: &[
            "Read status confirmations after adding/moving/removing orders.",
            "Check the right-side order readout before assigning patterns or exporting.",
        ],
        tip: "Status hints wrap to the current panel; the Inspector holds persistent order info.",
    },
];
