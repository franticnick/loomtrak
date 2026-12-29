//! Context-help topic content (static map pins, guide items, keys and details).

use crate::ui::context_help::*;

pub(crate) static ARRANGER_BLOCKS: &[HelpBlock] = &[
    b(
        0.00,
        0.00,
        0.715,
        0.19,
        "TOP BAR / DECK / TABS",
        Tone::Header,
    ),
    b(0.00, 0.20, 0.715, 0.10, "ARRANGER ACTIONS", Tone::Accent),
    b(
        0.00,
        0.31,
        0.715,
        0.55,
        "SLOTS x CHANNELS LANES",
        Tone::Panel,
    ),
    b(0.00, 0.87, 0.715, 0.06, "CH HEADER / BAR", Tone::Accent),
    b(0.715, 0.00, 0.285, 0.93, "SIDEBAR", Tone::Sidebar),
    b(0.00, 0.94, 0.715, 0.06, "STATUS BAR", Tone::Status),
];
pub(crate) static ARRANGER_ITEMS: &[HelpItem] = &[
    i("Top bar / deck / tabs", "Transport, song header, tabs and sidebar remain live while arranging; Ctrl+Shift+M opens the Arranger."),
    i("Arranger actions", "+New inserts a blank pattern slot; Dup clones the slot; Del removes; Up/Dn move; Copy/Cut/Paste copy full lanes; Pick edits a lane; To Pat bakes a slot; Save writes .loomtrak."),
    i("Arranger grid", "Row = song slot/order, column = channel. Pxx primary; *Pxx borrowed; OFF silenced. Double-click SLOT to play; right-click SLOT for menu; right scrollbar scrolls long songs."),
    i("Channel header/bar", "CHxx shows A/B/F/D route flags; ROUTE opens Routing for that channel, PAN opens the quick pan popup; < > arrows and thumb drag scroll channels."),
    i("Sidebar", "Instruments, Mixer faders/M/S/MSTR and Inspector stay available; F1 help sits above and preserves edits."),
    i("Status bar", "Hints and messages; inspector shows selected slot, primary pattern, current lane and store format."),
];
pub(crate) static ARRANGER_KEYS: &[HelpKey] = &[
    k("Up / Down", "Select slot"),
    k("Left / Right", "Select channel (Tab too)"),
    k("Enter / click", "Pick lane source"),
    k("Delete", "Reset cell to Primary"),
    k("O", "Silence lane (OFF)"),
    k("U", "Bake slot as new pattern"),
    k("Ins/Ctrl+Del", "Add / remove slot"),
    k("Ctrl+Up/Down", "Move slot"),
    k("Ctrl+Shift+S", "Save .loomtrak project"),
];

pub(crate) static ARRANGER_DETAILS: &[HelpDetail] = &[
    HelpDetail {
        body: "The top bar, deck, tabs and sidebar are shared by every editor and stay live while the Arranger is open. F1 opens help for the tab or dialog you are currently using; the overlay freezes editing until you close it and then returns you to the exact state underneath.",
        steps: &[
            "Use PLAY/PTN/STOP or F5/F6/F8 for transport while arranging.",
            "Switch editors with the top tabs or F2/F3/F4, F12, Ctrl+Shift+M and Ctrl+J; double-click a layer in F3 to edit it.",
            "Press F1 or Esc to close help without changing the song.",
        ],
        tip: "A dialog's ? button opens help for that dialog; TAB HELP jumps to the underlying tab's guide.",
    },
    HelpDetail {
        body: "+Slot inserts a new order slot after the selection (copying its lanes), -Slot removes it, Up/Down reorders slots, and Pick opens the Lane Source picker for the selected cell. TO PAT (U) is 'make unique': it combines the slot's primary pattern with every lane override and OFF lane into a new unique pattern, assigns that pattern to the slot and clears the slot's overrides. Save Proj writes the native .loomtrak project with the non-destructive matrix intact.",
        steps: &[
            "Select a lane and press Enter or click it to choose Primary, OFF or a borrowed pattern.",
            "To bake a slot: select it, check its lanes, then press U or click To Pat. The status line names the new Pxx pattern.",
            "To Pat is undoable with Ctrl+Z and needs a free pattern slot (limit 256).",
            "Use Save Proj / Ctrl+Shift+S instead when you want to keep the lane overrides editable later.",
        ],
        tip: "To Pat changes only the selected slot; with no overrides it still creates an independent copy of the primary pattern. XM/MOD export flattens lanes automatically, so To Pat is for editing the baked result in Pattern.",
    },
    HelpDetail {
        body: "Each row is a song slot (order) and each column is a channel lane. Pxx means the channel plays the slot's primary pattern (the pattern edited in Pattern and assigned to the slot's order); *Pxx borrows that channel column from another pattern; OFF silences the channel in this slot. The playing slot is highlighted red. Slot length follows the primary pattern: shorter sources read as empty rows and longer ones are clipped.",
        steps: &[
            "Choose a slot with Up/Down and a channel with Left/Right or Tab.",
            "Press Enter or click a cell to open the Lane Source picker for that cell.",
            "Press Delete to reset the lane to Primary, or O to toggle OFF/Primary.",
            "Edit the primary pattern in Pattern; use lane overrides only for per-slot changes.",
        ],
        tip: "Lanes reuse columns non-destructively: one drum pattern can back many slots while a single lead lane changes.",
    },
    HelpDetail {
        body: "The shared channel bar below the grid scrolls the visible channel window (8 channels at a time, up to 32). The < and > arrows page channels, clicking a track selects it and dragging the thumb scrolls continuously. Pattern and GRID use the same channel cursor, so moving here also changes the channel targeted by channel-wide Pattern/GRID actions.",
        steps: &[
            "Click the < or > buttons to page through channels.",
            "Click a channel track number or drag the scrollbar thumb.",
            "Use a horizontal wheel/trackpad gesture or Shift+wheel over the grid.",
        ],
        tip: "Moving the cursor past the visible edge channels also makes the channel bar follow the selection.",
    },
    HelpDetail {
        body: "The sidebar stays live in the Arranger: INSTRUMENTS previews and selects sounds, MIXER adjusts per-channel and master levels with mute/solo, and INSPECTOR reports the selected slot, primary pattern, active lane and undo/redo buttons. The sidebar is never frozen by the arranger itself; only the F1 help overlay sits above it while open.",
        steps: &[
            "Click an instrument row to select or preview it.",
            "Drag mixer faders or click M/S to mute or solo channels during playback.",
            "Use UNDO/REDO in the Inspector or Ctrl+Z/Ctrl+Y for slot and lane edits.",
        ],
        tip: "Mixer levels are playback/export settings; lane source overrides belong to the .loomtrak arranger matrix.",
    },
    HelpDetail {
        body: "The status bar shows short hints and the result of the last action (for example materializing a slot or saving a project). The Inspector repeats persistent context: selected slot, its primary pattern, the current lane source and the store format.",
        steps: &[
            "Read the status line after actions for confirmations or error messages.",
            "Use the Inspector for persistent slot/lane details once a status message fades.",
        ],
        tip: "F1 help never edits your song; closing it restores the same slot, cursor and lanes.",
    },
];

pub(crate) static JAM_BLOCKS: &[HelpBlock] = &[
    b(
        0.00,
        0.00,
        0.715,
        0.20,
        "TOP BAR / DECK / TABS",
        Tone::Header,
    ),
    b(0.00, 0.21, 0.53, 0.72, "4x10 CLIP GRID", Tone::Panel),
    b(0.55, 0.21, 0.164, 0.36, "JAM", Tone::Accent),
    b(0.55, 0.59, 0.164, 0.30, "SCALE", Tone::Panel),
    b(0.715, 0.00, 0.285, 0.93, "SIDEBAR", Tone::Sidebar),
    b(0.00, 0.94, 0.715, 0.06, "STATUS BAR", Tone::Status),
];
pub(crate) static JAM_ITEMS: &[HelpItem] = &[
    i("Top bar / deck / tabs", "Transport, song header and tabs; Ctrl+J opens Jam from anywhere outside a dialog."),
    i("Clip grid", "40 clips/page = song orders/slots. Click queues the clip for the next pattern boundary; Shift+click launches now."),
    i("Jam panel", "STATE/CLIP/NEXT readout, PLAY/STOP, page << >> and current preview note; tips at the bottom."),
    i("Scale lock", "Shared song-level scale & LOCK toggle (persisted in .loomtrak); snaps JAM, PATTERN, GRID, and MIDI notes. Octave is shared ([ / ])."),
    i("Sidebar", "Instruments, Mixer faders/M/S/MSTR and Inspector stay live while Jam plays."),
    i("Status bar", "Hints and messages; selected clip/scale summary."),
];
pub(crate) static JAM_KEYS: &[HelpKey] = &[
    k("Space", "Play selected / stop Jam"),
    k("Enter", "Launch selected clip"),
    k("Left / Right", "Previous / next page"),
    k("Up / Down", "Select clip"),
    k("Click / Shift", "Queue / launch immediately"),
    k("Piano keys", "Preview in scale (LOCK)"),
    k("Ctrl+J", "Open Live Jam"),
];

pub(crate) static JAM_DETAILS: &[HelpDetail] = &[
    HelpDetail {
        body: "Live Jam shares the top bar, song header and tabs with every editor; Ctrl+J opens it from anywhere outside a dialog. F1 explains the active tab or dialog. The sidebar stays live for choosing instruments and adjusting mixer levels while clips play.",
        steps: &[
            "Press Ctrl+J or click JAM to enter Live Jam.",
            "Use Space to start/stop Jam and Enter to launch the selected clip.",
            "Switch tabs to edit patterns/instruments; playback continues where applicable.",
        ],
        tip: "F1 help freezes clip interactions until closed and preserves the selected clip/page.",
    },
    HelpDetail {
        body: "The clip grid shows 40 clips per page, one per song order/slot, with order, pattern, row and event information. Clicking queues a clip to start at the next pattern boundary; Shift+click launches it immediately. Highlighted cells show the playing and queued states so you can plan transitions.",
        steps: &[
            "Choose a clip with arrows or click.",
            "Click to queue it, or Shift+click to launch immediately.",
            "Use Left/Right or page buttons to move between clip pages.",
        ],
        tip: "Clips follow arranger slot resolution, so lane overrides are heard in Jam and exports.",
    },
    HelpDetail {
        body: "The Jam panel summarises STATE, CLIP and NEXT, with PLAY/STOP, page << / >> and the current preview note. Tips below explain mouse/queue behaviour and the selected clip's context; scale-lock controls sit beside it in the panel.",
        steps: &[
            "Use PLAY/STOP or Space to control Jam transport.",
            "Page through clips with << / >> or Left/Right.",
            "Read NEXT to see which queued clip starts at the next boundary.",
        ],
        tip: "Queueing another clip before the boundary replaces the pending NEXT clip.",
    },
    HelpDetail {
        body: "Scale lock is song-level (persisted in .loomtrak) and shared across JAM, PATTERN, GRID, and MIDI preview/live recording. Toggle LOCK on/off, use < / > (or click the root) for C..B, and click the scale button (v) for the dropdown (Chromatic, Minor, Major, Dorian, Penta Min/Maj). In LOCK mode the pads show scale notes; when unlocked or Chromatic they show free chromatic pads.",
        steps: &[
            "Enable LOCK and pick a root with < / >.",
            "Click the scale button (v) and click a scale; Up/Down + Enter and Esc also work.",
            "Use [ / ] to shift the shared octave.",
            "Play piano keys, MIDI, or pads to hear notes snapped to the song scale.",
        ],
        tip: "Scale lock affects live input/auditions and syncs with GRID and PATTERN; it never rewrites existing pattern notes.",
    },
    HelpDetail {
        body: "The sidebar stays live in Jam: INSTRUMENTS selects/previews sounds, MIXER adjusts per-channel and master levels with mute/solo, and INSPECTOR shows selected clip/scale context plus undo/redo.",
        steps: &[
            "Click an instrument row to select it for editing/preview.",
            "Adjust mixer faders or mute/solo channels while Jam plays.",
            "Use Inspector undo/redo for edits made while auditioning.",
        ],
        tip: "Mixer changes take effect immediately during Jam playback.",
    },
    HelpDetail {
        body: "The status bar reports hints and the selected clip/scale summary; queue, launch and edit confirmations appear here as short messages.",
        steps: &[
            "Read the status line after queueing/launching clips.",
            "Check the selected clip/scale readout before switching pages.",
        ],
        tip: "The Jam panel repeats the persistent STATE/CLIP/NEXT state.",
    },
];

pub(crate) static GRID_BLOCKS: &[HelpBlock] = &[
    b(
        0.00,
        0.00,
        0.715,
        0.19,
        "TOP BAR / DECK / TABS",
        Tone::Header,
    ),
    b(0.00, 0.20, 0.715, 0.10, "GRID CONTROLS", Tone::Accent),
    b(0.00, 0.31, 0.715, 0.58, "16-STEP COLUMN GRID", Tone::Panel),
    b(0.715, 0.00, 0.285, 0.93, "SIDEBAR", Tone::Sidebar),
    b(0.00, 0.94, 0.715, 0.06, "STATUS BAR", Tone::Status),
];
pub(crate) static GRID_ITEMS: &[HelpItem] = &[
    i("Top bar / tabs", "Transport and deck stay live; F4, Ctrl+Shift+B or the GRID tab opens this screen."),
    i("GRID controls", "Setup: R record+slice audio, S slice selected sample, C custom SID kit, L Loom3 preset list, A acid sequencer, < >/AUTO target, group, LOOM3 preset card or drum/SID kit. Editor: < >/Tab switch GRID; click the GRID title for a list of existing GRIDs; ACID/STEP toggle; +COL/-LAST, PICK, NOTE, ROOT, FX, pages, NEW PAT, PLAY PAT."),
    i("Column grid", "Columns map 1:1 to channels (CHxx-II); existing notes show as steps. Right-click SOUND PALETTE (sounds + OFF key-off); click/drag paints, double-click clears. Loom3 columns show ACC/SLD indicators (Shift+A/S). Piano keys play+write (Loom3 live acid voice); K toggles KEY JAM preview-only; Up/Down pitch blips. 1-channel Loom3 GRIDs open horizontal LOOM3 ACID view with 6 live knobs, NOTE/OCT/GATE/ACC/SLD/CUT-RES lanes, a < preset name (i/N) > selector (arrows cycle; click name or I opens the list), RAND/MUT/ROT/OCT/CLR. Their STEP view shows up to four page columns side by side (PAGE 1..4): click/drag edits any page, page headers select and preview just that page, plain arrows flow across pages, and PLAY previews all pages one after another."),
    i("Sidebar", "Normal instrument list: INSTRUMENTS selects/previews and manages slots/groups, MIXER adjusts levels with mute/solo, INSPECTOR shows GRID state and undo/redo."),
    i("Status bar", "Hints and recent messages (painting, palette, FX, column edits); Inspector shows active GRID, page, cursor and paint/note/scale context."),
];
pub(crate) static GRID_KEYS: &[HelpKey] = &[
    k("Ctrl+Shift+B", "Open GRID (also F4)"),
    k("Space/Shift+Spc", "Play-pause/restart; F6 pattern"),
    k("Arrows/Tab", "Move/cross/select (Shift)"),
    k("Enter / Sh+A,S", "Paint/HIT-TIE; ACC/SLD"),
    k("Piano keys [ ]", "Play+write; octave; K=JAM"),
    k("- / =", "Velocity level 1..8"),
    k("Ctrl+E", "Euclid / random generator"),
    k("Ctrl+Up/Dn F O", "Rotate / flip / invert block"),
    k("Ctrl+C / X / V", "Copy/cut/paste; click places"),
];

pub(crate) static GRID_DETAILS: &[HelpDetail] = &[
    HelpDetail {
        body: "GRID shares the transport, song header and tabs with every editor. Open it with F4, Ctrl+Shift+B or the F4 GRID tab; F1 follows whichever tab is active. The sidebar returns to the normal instrument list while GRID is open; right-click inside the grid opens the floating SOUND PALETTE instead of a context menu.",
        steps: &[
            "Press F4 or click the F4 GRID tab.",
            "Create a GRID from a recording (R), selected sample (S), group, drum/SID kit, custom SID kit (C), LOOM3 preset card, or ACID SEQUENCER (A); L opens all LOOM3 presets.",
            "Switch between GRIDs with < > / Tab, click the GRID title for a list of existing GRIDs, or click L3/GR badges in Pattern headers.",
        ],
        tip: "F1 help freezes GRID editing; close it with F1 or Esc to return to the same cursor and popup state.",
    },
    HelpDetail {
        body: "In setup, RECORD AUDIO (R) records a new instrument then opens Slice set to Instrument Group + GRID; SLICE SAMPLE (S) does the same for the selected audio sample. TARGET CHANNELS < > / AUTO chooses the start channel; clicking a group, kit, LOOM3 preset card or ACID SEQUENCER (A) attaches a non-destructive GRID without clearing pattern data; ALL PRESETS (L) picks a built-in or custom LOOM3 preset for a new GRID. SID kit cards and CUSTOM (C, mark 2-16 SID presets) create live SID instruments with root notes in a Group + GRID. Multi-column GRIDs add a collapsible Pattern group; single-channel GRIDs stay standalone with clickable L3/GR header badges. In the editor, ACID/STEP toggles the vertical column grid and horizontal 16-step LOOM3 ACID view (6 live knobs, NOTE/OCT/GATE/ACC/SLD/CUT-RES lanes, a clickable < preset name (i/N) > selector with arrows to cycle and I / clicking the name to open the built-in + custom list, RAND, MUT, rotate, octave, clear). For a single-column Loom3 GRID, STEP view shows up to four PAGE columns side by side; click or drag-paint any page to edit it, headers select and loop just that page, arrows flow across pages, and PLAY loops all pages. Clicking the GRID title lists existing GRIDs in both views.",
        steps: &[
            "Use < / > or Left/Right in setup to choose CHxx; Home resets to AUTO append.",
            "Click PICK / a column header for its default instrument, or click NOTE's SCALE value (v) for the scale dropdown; OFF selects key-off.",
            "Press FX or Shift+Enter for effects with draft preview; Apply Next walks GRID steps.",
            "Use +COL / -LAST to grow or detach the rightmost column without deleting data.",
        ],
        tip: "+ COL uses the active palette paint color when set; key/scale and FX badges follow GRID data.",
    },
    HelpDetail {
        body: "Columns map 1:1 to consecutive channels and rows run top-to-bottom in 16-step pages (LOOM3 ACID shows the same 16 rows left-to-right; single-column Loom3 STEP view lays up to four pages side by side as PAGE 1..4 columns, with page-local block selection and cross-page click/drag editing). Any real note appears as a lit step colored by its instrument slot. Right-click opens SOUND PALETTE (sounds + OFF key-off; or sets GATE=OFF / clears CUT-RES lock in ACID view). On Loom3 columns, unaccented steps use vol 0x40 (below the 0x48 accent threshold); Shift+A/Shift+S toggle accent/slide, and cells show orange/cyan badges or edge bars. Rhythm tools (Ctrl+E, Ctrl+Up/Dn, F, O, Ctrl+Left/Right, Ctrl+D) are undoable.",
        steps: &[
            "Right-click the grid, hover a swatch to preview, click to pick the paint color.",
            "Click/drag cells to paint; click a matching cell to keep; double-click clears.",
            "Shift+drag a block, then Ctrl+E generator or Ctrl+Up/Down, F, O, Ctrl+Left/Right.",
            "Press Ctrl+D to copy the block to the next page; horizontal wheel scrolls columns.",
        ],
        tip: "Existing notes in the channel span show as steps even if created in Pattern; every rhythm operation is undoable.",
    },
    HelpDetail {
        body: "The sidebar stays live on GRID with the normal instrument list: INSTRUMENTS selects/previews sounds and manages slots/groups, MIXER adjusts per-channel and master levels with mute/solo, and INSPECTOR shows GRID state plus undo/redo. The SOUND PALETTE is a floating popup over the grid, not the sidebar; right-click the grid to open it.",
        steps: &[
            "Click an instrument row to select it or audition it.",
            "+ / - add or remove instruments; Shift/Ctrl-click rows + Del removes; Ctrl+G groups.",
            "Adjust mixer levels or use Inspector undo/redo while editing.",
        ],
        tip: "Sidebar instrument selection is the fallback for + COL when no palette paint color is active.",
    },
    HelpDetail {
        body: "The status bar shows GRID hints and recent action messages (painting, palette choice, FX apply, column add/remove). The Inspector shows active GRID, page, cursor and paint/note/scale context, and the right-side status repeats current GRID/cursor info.",
        steps: &[
            "Read the left hints for current GRID setup/editor controls.",
            "Check the status line after painting, FX Apply or column edits.",
            "Use the Inspector for persistent GRID name, page and column details.",
        ],
        tip: "F1 help never edits GRID; closing returns to the same cursor, page and popups.",
    },
];

pub(crate) static VIS_BLOCKS: &[HelpBlock] = &[
    b(
        0.00,
        0.00,
        0.715,
        0.20,
        "TOP BAR / DECK / TABS",
        Tone::Header,
    ),
    b(0.00, 0.21, 0.715, 0.34, "CHANNEL SCOPES", Tone::Panel),
    b(0.00, 0.56, 0.448, 0.37, "SPECTRUM", Tone::Good),
    b(0.450, 0.56, 0.265, 0.37, "STEREO", Tone::Accent),
    b(0.715, 0.00, 0.285, 0.93, "SIDEBAR", Tone::Sidebar),
    b(0.00, 0.94, 0.715, 0.06, "STATUS BAR", Tone::Status),
];
pub(crate) static VIS_ITEMS: &[HelpItem] = &[
    i("Top bar / deck / tabs", "Transport and song header. Click the deck SCOPE box to flip it to a mini spectrum; Ctrl+K opens this screen."),
    i("Channel scopes", "Triggered oscilloscope per channel (post volume, auto-gain). Click to mute/unmute; the cursor channel has a brighter frame."),
    i("Spectrum", "40 LED bars, 30 Hz-18 kHz (2048-point FFT, +3 dB/oct tilt) with falling white peak caps."),
    i("Stereo", "Mid/side vectorscope: mono is a vertical line, wide stereo spreads out. COR: +1 mono, 0 wide, -1 out of phase."),
    i("Sidebar", "Instruments, Mixer and Inspector stay live; the Inspector shows stereo correlation and channel count."),
    i("Status bar", "Hints and messages; stereo correlation is repeated on the right."),
];
pub(crate) static VIS_KEYS: &[HelpKey] = &[
    k("Ctrl+K", "Open the Visualizer"),
    k("Click scope", "Mute / unmute channel"),
    k("Click SCOPE", "Deck waveform / spectrum"),
    k("F5 / F8", "Play song / stop"),
];

pub(crate) static VIS_DETAILS: &[HelpDetail] = &[
    HelpDetail {
        body: "The Visualizer uses the shared top bar, song header, tabs and transport; Ctrl+K opens it from anywhere outside a dialog. Click the deck SCOPE box to flip the waveform to a mini spectrum. F1 help follows the active tab like everywhere else.",
        steps: &[
            "Press Ctrl+K or click VIS to open the Visualizer.",
            "Click the deck SCOPE box to switch waveform/spectrum.",
            "Switch tabs to edit while playback continues.",
        ],
        tip: "The visualizer is read-only diagnostics; F1 help pauses interaction until closed.",
    },
    HelpDetail {
        body: "Each channel has a triggered oscilloscope showing post-volume signal with auto-gain. Clicking a scope toggles mute/unmute for that channel; the cursor channel has a brighter frame so you can identify lanes across the screen.",
        steps: &[
            "Play the song so scopes trigger on notes.",
            "Click a channel scope to mute or unmute it.",
            "Move the channel cursor to highlight a lane's frame.",
        ],
        tip: "Mute state is shared with the mixer M buttons.",
    },
    HelpDetail {
        body: "The spectrum is a 40-band LED analyzer covering roughly 30 Hz to 18 kHz using a 2048-point FFT with +3 dB/octave tilt and falling white peak caps. It shows the full mix energy and decays smoothly after transients.",
        steps: &[
            "Watch low/mid/high bands while playing to balance a mix.",
            "Use peak caps to spot resonant or overly bright bands.",
        ],
        tip: "The deck mini spectrum uses the same analysis data in a compact strip.",
    },
    HelpDetail {
        body: "The stereo vectorscope draws mid/side stereo content: mono material forms a vertical line, wide stereo spreads out, and inverted phase leans horizontally. The COR meter reads +1 for mono, about 0 for wide stereo and -1 for out-of-phase content.",
        steps: &[
            "Check the COR readout and shape while playing.",
            "Investigate distortion or very wide shapes if COR drops near negative values.",
        ],
        tip: "A mostly vertical shape is normal for mono drum samples; wide pads spread the trace.",
    },
    HelpDetail {
        body: "The sidebar stays live on Visualizer: INSTRUMENTS selects/previews sounds, MIXER adjusts channel/master levels with mute/solo, and INSPECTOR shows stereo correlation and channel count plus undo/redo. Changes update the scopes immediately.",
        steps: &[
            "Drag mixer faders or press M/S to see scope/spectrum changes.",
            "Use the Inspector to read correlation and channel count.",
        ],
        tip: "Muting a channel removes it from the mix display as well as audio.",
    },
    HelpDetail {
        body: "The status bar shows visualizer hints and messages; stereo correlation is repeated on the right side along with active context. It updates live with playback.",
        steps: &[
            "Read the right-side COR value for a numeric phase check.",
            "Watch status messages when changing mixer/mute state.",
        ],
        tip: "Peak caps and meters settle over a few frames after stopping playback.",
    },
];

pub(crate) static HELP_BLOCKS: &[HelpBlock] = &[
    b(
        0.00,
        0.00,
        0.715,
        0.19,
        "TOP BAR / DECK / TABS",
        Tone::Header,
    ),
    b(0.00, 0.20, 0.32, 0.72, "GLOBAL KEYS", Tone::Panel),
    b(0.34, 0.20, 0.32, 0.72, "PATTERN KEYS", Tone::Panel),
    b(0.715, 0.00, 0.285, 0.93, "SIDEBAR", Tone::Sidebar),
    b(0.00, 0.94, 0.715, 0.06, "STATUS BAR", Tone::Status),
];
pub(crate) static HELP_ITEMS: &[HelpItem] = &[
    i("Top bar / tabs", "Click MANUAL inside F1 to open this full cheat sheet without leaving your editor."),
    i("Left columns", "Global keys, mouse/window tips, Mixer/MSTR, workflow shortcuts and engine/export notes."),
    i("Right columns", "Pattern editor keys, piano mapping, volume-column commands, effect letters, Live Jam and sample ops."),
    i("Sidebar", "Instruments, Mixer and Inspector stay accessible when the help overlay is closed."),
    i("Status bar", "Hints and messages. Press F1 or `? F1` on any screen/dialog for the visual contextual guide."),
];
pub(crate) static HELP_KEYS: &[HelpKey] = &[
    k("F1", "Contextual visual help"),
    k("Ctrl+T", "LoomTrak Academy tour"),
    k("F2/F3", "Pattern / Instrument"),
    k("F12", "Orders & song settings"),
    k("F9/F10/F11", "Open / Save XM / Export WAV"),
    k("Ctrl+Shift+S", "Save .loomtrak project"),
    k("Ctrl+M", "Export ProTracker MOD"),
    k("Esc", "Stop / close / back to Pattern"),
    k("Ctrl+Shift+W/R", "Pattern WAV / rescan MIDI"),
];

pub(crate) static HELP_SCREEN_DETAILS: &[HelpDetail] = &[
    HelpDetail {
        body: "The full cheat sheet opens directly inside the F1 overlay (via MANUAL) so your active editor tab and cursor stay untouched. Press Esc or BACK to return to contextual help, or F1 to close completely.",
        steps: &[
            "Use top tabs or function shortcuts to switch editors.",
            "Press F1 on any tab to open its contextual map and detail pages.",
            "Press BACK/Esc to return to contextual help, or F1 to close.",
        ],
        tip: "The active tab is always highlighted; F1 help starts with that tab's topic.",
    },
    HelpDetail {
        body: "The left manual columns cover global keys, mouse/window tips, sidebar mixer and MSTR controls, pattern block tips, and engine/export notes. Sections are ordered from global navigation to specialized pattern editing.",
        steps: &[
            "Scan GLOBAL KEYS for transport, file and clipboard shortcuts.",
            "Use WINDOW & SIDEBAR for mouse, mixer and MSTR behaviour.",
            "Check ENGINE & EXPORT before saving MOD/exporting WAV.",
        ],
        tip: "For task-specific help, press F1 rather than reading the whole manual.",
    },
    HelpDetail {
        body: "The right manual columns list Pattern editor shortcuts, low/high piano key mappings, volume-column commands and effect letters, plus Live Jam and sample-editor operations. Effect letters include the XM effect commands accepted in pattern cells.",
        steps: &[
            "Find piano mappings for entering notes by computer keyboard.",
            "Use VOLUME COLUMN COMMANDS for set-volume/slide/pan shortcuts.",
            "Look up effect letters and example bytes before entering hex effects.",
        ],
        tip: "FX Assist (Enter on a cell) lets you choose effects by name without memorizing hex.",
    },
    HelpDetail {
        body: "Contextual help overlays above the screen and preserves everything underneath. Click MANUAL inside F1 for the full keyboard, mouse, effect and engine reference without losing your place.",
        steps: &[
            "Click an instrument to select/preview it without leaving the manual.",
            "Use mixer controls or open AUDIO for limiter information.",
            "Press F1 for contextual help and close it to return to the manual.",
        ],
        tip: "Close F1 anytime to return to the exact screen, cursor and sidebar state underneath.",
    },
    HelpDetail {
        body: "The status bar shows hints and messages, including help shortcuts. Press F1 or click ? F1 on any screen/dialog for the visual contextual guide; inside the guided overlay click any map pin or legend row to open a deeper detail page.",
        steps: &[
            "Press F1 on any tab/dialog for its contextual map.",
            "Click pins/rows or press 1-9 to open detail pages.",
            "Use Esc to step back from detail to map; F1 closes help.",
        ],
        tip: "Help is read-only: closing it returns you to the same song state.",
    },
];

pub(crate) static TUTORIAL_BLOCKS: &[HelpBlock] = &[
    b(
        0.00,
        0.00,
        0.715,
        0.19,
        "TOP BAR / DECK / TABS",
        Tone::Header,
    ),
    b(
        0.00,
        0.20,
        0.715,
        0.64,
        "LESSON / TRY IT / KEYS",
        Tone::Panel,
    ),
    b(
        0.00,
        0.85,
        0.715,
        0.08,
        "PREV / NEXT / OPEN / EXIT",
        Tone::Accent,
    ),
    b(0.715, 0.00, 0.285, 0.93, "SIDEBAR", Tone::Sidebar),
    b(0.00, 0.94, 0.715, 0.06, "STATUS BAR", Tone::Status),
];
pub(crate) static TUTORIAL_ITEMS: &[HelpItem] = &[
    i("Top bar / deck / tabs", "Transport and editors stay reachable; Ctrl+T returns to the tour at the same lesson."),
    i("Lesson card", "Title, explanation, TRY IT checklist and KEYS strip. OPEN jumps to the editor the lesson describes."),
    i("Footer controls", "PREV/NEXT move lessons, OPEN <screen> opens the linked editor, EXIT TOUR (Esc) returns to Pattern."),
    i("Sidebar", "Instruments, Mixer and Inspector remain live; F1 opens contextual help for this lesson."),
    i("Status bar", "Hints and lesson navigation reminders; tutorial progress is remembered while LoomTrak stays open."),
];
pub(crate) static TUTORIAL_KEYS: &[HelpKey] = &[
    k("Ctrl+T", "Open / return / close tour"),
    k("Left / Right", "Previous / next lesson"),
    k("Enter / Space", "Next lesson"),
    k("Home / End", "First / last lesson"),
    k("Esc", "Exit tour to Pattern"),
    k("F1", "Contextual help for this screen"),
];

pub(crate) static TUTORIAL_DETAILS: &[HelpDetail] = &[
    HelpDetail {
        body: "LoomTrak Academy keeps the transport, editors and sidebar reachable while you follow the tour. Ctrl+T opens the tour or returns to the same lesson; F1 explains the tutorial screen. The tour remembers progress while the app stays open.",
        steps: &[
            "Press Ctrl+T to open or resume the tour.",
            "Use OPEN targets to jump to the described editor.",
            "Press Esc to exit back to Pattern.",
        ],
        tip: "After jumping to an editor, Ctrl+T returns you to the remembered lesson.",
    },
    HelpDetail {
        body: "The lesson card shows the title, a plain-language explanation, a TRY IT checklist and a KEYS strip. OPEN <screen> jumps directly to the editor the lesson describes so you can practise immediately.",
        steps: &[
            "Read the lesson and try the TRY IT items.",
            "Press OPEN to jump to the suggested editor.",
            "Return with Ctrl+T to continue the tour.",
        ],
        tip: "Lessons are numbered and show progress across the top of the card.",
    },
    HelpDetail {
        body: "Footer controls move between lessons: PREV/NEXT or Left/Right (also Up/Down, PgUp/PgDn), Enter/Space advances, Home/End jump to first/last and EXIT TOUR or Esc returns to Pattern. OPEN opens the linked editor.",
        steps: &[
            "Use Left/Right or PREV/NEXT to step lessons.",
            "Press Home/End for first/last lesson.",
            "Click EXIT TOUR or press Esc to leave the tour.",
        ],
        tip: "Finishing the last lesson returns to Pattern with a completion status.",
    },
    HelpDetail {
        body: "The sidebar stays live during the tour: INSTRUMENTS previews/selects sounds, MIXER adjusts playback levels and INSPECTOR shows state plus undo/redo. Contextual help overlays above and does not interrupt lesson progress.",
        steps: &[
            "Try instrument previews or mixer changes during a lesson.",
            "Open F1 help on the lesson card for screen-specific context.",
        ],
        tip: "Tutorial progress is separate from undo history; sidebar actions work normally.",
    },
    HelpDetail {
        body: "The status bar shows hints and navigation reminders for the tour. Lesson progress is remembered while LoomTrak stays open, and completion/finish messages appear here.",
        steps: &[
            "Check the footer/status hints for lesson navigation keys.",
            "Use F1 if lesson controls are unclear.",
        ],
        tip: "Closing the app ends the current tutorial progress; reopen with Ctrl+T.",
    },
];

// ---------------------------------------------------------------------------
// Dialog topics
// ---------------------------------------------------------------------------
