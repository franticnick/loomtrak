# LoomTrak User Guide

Welcome to **LoomTrak**, a dual-engine retro tracker for FastTracker II XM and
ProTracker MOD modules. This guide teaches the workflow from first launch to
arranging and exporting a song.

There are four ways to learn:

- **Contextual visual help:** press **`F1`** (or the top-bar **`? F1`**
  button) on any screen, or click **`?`** in any dialog / press **`F1`** while
  a dialog is open. The overlay explains every region of what is in front of
  you with an annotated map and numbered guide.
- **In the app:** press **`Ctrl+T`** for the 10-lesson **LoomTrak Academy**
  guided tour (Left/Right move between lessons; the **OPEN …** button jumps
  straight to the editor being described). Click **`MANUAL`** inside **`F1`**
  for the full key reference without leaving your editor.
- **In this guide:** read the chapters below or jump to the
  [workflow recipes](#workflow-recipes).
- **Deep reference:** see the [Reference](REFERENCE.md) for complete controls,
  effects, MOD format/export details and CLI options; build and install steps
  are in [Building & CLI](BUILDING_AND_CLI.md#quick-start).
- **MIDI & Launchkey:** see the dedicated
  [MIDI Keyboard & Launchkey Mini MK3 guide](MIDI_AND_LAUNCHKEY.md) for every
  message, pad LED color, knob mapping and troubleshooting step.

---

## Your first 5 minutes

1. **Listen:** press **`F5`** (or **`Space`**) to play the built-in *Neon Circuit* demo. Press **`P`** to pause/resume in place and **`F8`** to stop (`Shift+F8` panics all voices/previews off).
2. **Edit a note:** press **`F2`** (Pattern), **`Ctrl+Space`** to turn on **EDIT** (amber border), move with arrows, and press piano keys (`Z S X D…` / `Q 2 W 3…`). Press **`Ctrl+Enter`** to jump straight to the instrument under the cursor.
3. **Add an effect without hex:** press **`Enter`** on a row to open **FX Assist**, pick an effect by name or preset, and press **`Enter`** to apply (or **`Shift+Enter`** to step to the next row).
4. **Build a beat:** press **`F4`** (or **`Ctrl+Shift+B`**) for the **GRID** step sequencer. Pick a drum kit or group, click steps, and press **`Space`** / **`F5`** (the top-bar play button switches label to **`GRID`**) to loop just that page.
  5. **Save safely:** press **`Ctrl+Shift+S`** for a lossless native `.loomtrak` project (keeps arranger lanes, groups, GRID layouts, Sound Lab / SID recipes, embedded audio and true stereo samples). Export **`F10`** XM, **`F11`** WAV, or **`Ctrl+M`** MOD when sharing with other trackers (XM/MOD saves downmix stereo samples to mono and warn about native-only data that will be flattened/omitted).

---

## 1. First launch

```bash
cargo build --release
./target/release/loomtrak                 # opens with the Neon Circuit demo
./target/release/loomtrak song.xm         # open an XM
./target/release/loomtrak song.mod        # open a ProTracker MOD
./target/release/loomtrak song.s3m        # open a Scream Tracker 3 module (converted)
./target/release/loomtrak song.it         # open an Impulse Tracker module (converted)
./target/release/loomtrak song.sid        # import a C64 SID/PSID file (converted)
./target/release/loomtrak song.loomtrak   # open a native project
```

The default window opens at 1920×1080 from a 960×540 logical VGA-style canvas
and is freely resizable (16:9 content scales with aspect-fit letterboxing).
On Linux ARM64 (e.g. Raspberry Pi OS) it defaults to the 960×540 window to keep
software scaling light (`--scale 2` for FullHD). Use `--scale 1` on any small
display. If no audio device is available, playback and VU meters continue in
silent clock mode.
On X11 the window icon (a cyan L, yellow waveform and magenta playhead) is set
automatically. To get a desktop-menu/dock launcher—and an icon under Wayland,
where compositors read it from the installed entry—install
`assets/loomtrak.desktop` and `assets/icons/` as shown in the README.

The built-in eight-channel demo song starts stopped, with all eight lanes
populated in the initial pattern view. Press **`F5`** to play it, **`P`** to
pause/resume, and **`F8`** to stop.

---

## 2. The screen at a glance

- **Top bar:** LoomTrak logo, engine badge (`XM-LIN` / `PT-AMI`), song name
  (click the title to open the **Song / Songs in Folder** dialog with new/save/
  save-as/project/export actions and the folder picker; press `I` for Song
  Info), transport buttons **PLAY** (dynamically reads **`GRID`** on the GRID screen and **`SEL`** when a Pattern selection loop is armed), **PTN**,
  **STOP**, **PAUSE/RESUME**, **REC**, transport state, **`RESCAN`** (reconnect
  MIDI inputs), **`PAT WAV`** (export the current pattern as WAV once) and the
  **`? F1`** button (opens contextual visual help for the current screen).
- **Deck (top strip):**
  - *Instrument panel*: selected instrument/sample, volume/finetune/panning,
    fadeout/vibrato summary and sample waveform preview.
  - *Module panel*: order/pattern, row/speed/BPM, channels/global volume,
    engine mode, elapsed time and oscilloscope.
  - *Order list (expanded)*: compact song-order lane matrix across the full
    deck width. Each row shows the order number and per-channel lane cells just
    like the **ARRANGER** (`Pxx` primary, `*Pxx` override, `OFF`), with the visible
    channels following the horizontal scrollbar (or horizontal wheel) when the
    module has more than six channels. Click the order gutter to select/jump;
    wheel steps orders; footer buttons `+`/`-` add/remove orders, `N` creates a
    new pattern/order, and `P-`/`P+` assign the previous/next pattern to the
    selected order. Creating a pattern from Orders (New Pat, deck `N`) opens
    it immediately in the Pattern editor. Click a lane cell with the **left mouse button** to
    increase its pattern number, or the **right mouse button** to decrease it
    (wraps across patterns; equal to the order's primary pattern resets to
    primary; `OFF` enters at the first/last pattern). Edits are undoable.
- **Tabs:** `F2 PATTERN`, `F3 INST` (instrument + mixed LAYERS + sample child
  editor; double-click a layer to edit it), `F4 GRID` (`F4` or `Ctrl+Shift+B`), `F12 SONG` (Song settings & pattern usage), `ARRANGER` (Song Arranger), `JAM` (Live Jam),
  and `VIS` (Visualizer, `Ctrl+K`). The full cheat-sheet **MANUAL** lives inside
  **`? F1`** (`MANUAL` footer button); the guided tour is on **`Ctrl+T`**.
- **Main editor (left, 686 px logical):** the active screen.
- **Persistent right sidebar:**
  - **INSTRUMENTS** — scrollable list of all 128 instrument slots (`01`–`80`
    hex) with each instrument's name (or its first sample name when unnamed)
    and non-empty sample count. Live generator / SID instruments show a tiny
    3×4 colour marker dot: magenta (**SID**), cyan (**Synth**), orange
    (**Drum**) and yellow (**FX**); plain audio samples stay blank. The active
    instrument is highlighted and marked
    `>`; click a row or use the wheel to select it, drag the scrollbar or click
    its track to browse. Unused slots show `--`. This is also the fastest way to
    read instrument-name messages and credits embedded in XM/MOD modules (MOD
    sample names appear as instrument names too). Clicking an instrument row
    selects it and previews its C-4 mapped sample (or first non-empty sample);
    clicking another switches preview, while double-clicking an instrument row
    jumps straight to its sound editor (on any screen): a single generator/SID
    layer opens Sound Lab, a single audio layer opens the Sample editor, an
    empty slot opens the New Layer chooser, and a multi-layer instrument opens
    the F3 layer hub. Right-click an instrument row to rename it (undoable).
    **Shift-click** selects a contiguous range (which also prepares an
    instrument group silently for `Ctrl+G` on F3; see **Instrument groups**
    below); **Ctrl-click** toggles rows for cherry-picked multi-selection; `Esc`
    clears. The panel header has tiny **+** and **-** buttons: **+** opens the
    **Add Instrument** chooser (new blank slot, import audio as a new
    instrument, Starter Kit, a new Loom3 instrument from any LOOM3 preset, or one of
    the five built-in drum kits as instruments + sidebar group), while **-** clears all selected non-empty
    instruments after one confirmation (samples, sample map and envelopes;
    pattern notes keep their instrument numbers and the removal is one undo
    step). With a group header selected, **-** asks you to select an instrument
    first. Order
    navigation lives in the deck **ORDER** list, `ARRANGER`, and `F12 SONG`
    screen.
  - **AUDIO strip** — compact always-visible monitor between Instruments and
    Mixer: smoothed DSP load bar/percent, held pre-limiter peak (`-inf`/whole
    dB, slowly released and refreshed 8×/sec so digits stay calm), `L`
    limiter-hit count and `C` hard-clip count. Click anywhere on it to open
    **Audio Monitor & Limiter**.
  - **MIXER** — 10 channels per page: channel, note, instrument, numeric value
    + draggable bar, VU, **M** (always mutes) and **S** (always solos). Header
    mode buttons switch the strips: **VOL** (volume 0–200%, default 100%),
    **PAN** (balance 0–255, 128 = centre, bipolar bar) or **WID** (stereo width
    0–200%, default 100% = unchanged, 0% = mono, 200% = wide). Click the numeric
    value to reset the active parameter for that channel. The bottom **MSTR**
    strip controls master output (0–200%) with **−**/**+** or dragging; click
    its percentage to reset 100%. Wheel pages banks.
  - **INSPECTOR** — engine/playback state, screen context, current cell,
    selection/clipboard, loop/envelope/lane details, quick tips and always-visible
    **UNDO**/**REDO** buttons showing history counts.
- **Status bar (bottom, full width):** hover hints for the control under the
  mouse, recent status messages (including labeled Undo/Redo previews), and
  right-side cursor/engine information (an amber `PAT XX*` badge indicates a
  detached pattern edit differing from the current order slot).

**Scrollbars:** every list scrollbar (file browser, Orders list, sidebar
instrument list, deck order list, Pattern rows, Lane picker) supports clicking
the track to jump, dragging the thumb, and the mouse wheel over the list.
Pattern/Arranger channel bars additionally have `<`/`>` arrow buttons.

### Contextual help (`F1`, `?` buttons and in-overlay `MANUAL`)

LoomTrak's help is modelled on Bitwig's contextual popups: it explains the
screen or dialog you are looking at instead of dumping a generic key list.

- **Open:** press **`F1`** on any screen, click the top-bar **`? F1`**
  button, or press **`F1`** / click the **`?`** button in the top-right of any
  dialog. Every dialog has this **`?`** button; the help overlay preserves the
  dialog and its unsaved input underneath.
- **What you see:** the left side is an annotated **SCREEN MAP** of the current
  screen/device with numbered pins, plus a **KEY SHORTCUTS** list. The right
  side gives a short summary and a numbered plain-language legend matching each
  pin. Current topic and position (`TOPIC 03/10`) appear in the header. F1
  always starts from the active top tab; when a dialog is open, the header
  shows `opened from <tab>` and a **`TAB HELP`** button jumps to that tab's
  topic without closing the dialog.
- **Go deeper:** click any yellow map pin or numbered guide row (or press
  **`1`–`9`**) to open a detail page with a **DEEP DIVE** explanation,
  **HOW TO USE** steps, a **TIP**, a clickable **RELATED AREAS** list and full
  shortcuts. Click related entries or use `Left`/`Right`/`Up`/`Down`/wheel to
  move between them. For Arranger, the **Arranger actions** detail explains
  **To Pat** (bake the slot's lanes into a new unique pattern and clear its
  overrides).
- **Back / browse:** in a detail page, `Esc` or `Backspace` (or **`BACK`**)
  returns to the topic map; on the map, use **`< PREV`** / **`NEXT >`**,
  `Left`/`Right` + Up/Down/PgUp/PgDn, or the mouse wheel to cycle all 10 screen
  topics (and the current dialog topic when help was opened over a dialog).
- **Close:** `F1` closes the overlay from anywhere (or `Esc` from the topic
  map) and returns to the exact screen or dialog state underneath. Piano/MIDI
  notes and Launchkey shortcuts are ignored while help is open.
- **Full manual / tour:** on a screen (not over a dialog) the footer also has
  **`MANUAL`** (switches the overlay to the full static cheat sheet without
  changing your tab or cursor; `Esc`/`BACK` returns to the topic map) and
  **`TOUR`** (opens LoomTrak Academy).
- **Coverage:** all 9 editor/reference screens (Pattern, Instrument, Sample,
  Orders, Song Arranger, Live Jam, GRID, Tutorial, Visualizer) plus the
  in-overlay Manual, and File open/save/
  project/WAV/MOD/import, FX Assist, Pattern Tools, Sound Lab, WAV export
  progress, Lane Source picker, GRID instrument picker, Add Instrument chooser,
  Song / Songs in Folder, Song Info, Import Notes, Audio Monitor & Limiter,
  Record Audio, Render to Sample, Slice Sample, Confirm, Prompt and Message dialogs.

---

## 3. Transport, pause and playback follow

| Key / mouse | Action |
|---|---|
| `Space` / `F5` | `Space` toggles play/pause in place (starts when stopped, pauses/resumes when playing); `Shift+Space` restarts from the beginning (current pattern from row 0, the armed `Loop?` selection from its first row, or the GRID page preview from its first step); `F5` plays from the beginning. On Pattern with a block selected and `Loop?` ticked, either starts/pauses that block preview |
| `F6` | Loop the current pattern |
| `F7` | Play from the cursor's order and row |
| `F8` | Stop (clears pause) |
| `P` or `Pause` | Pause / resume in place |
| `Esc` | Stop when playing; otherwise cancel selection/dialog or return to Pattern |
| `Ctrl+F` | Toggle playback follow |
| `Ctrl+J` | Open Live Jam |

**Pause** freezes row, tick, fractional frame timing, envelopes, effect memory
and sample positions. While paused the audio goes silent and VU meters decay;
piano previews can still sound. Resuming continues exactly where you stopped.
Starting playback again or pressing Stop clears pause.

When playback follow is on, the Pattern screen keeps the playing row centered
and scrolls the pattern stream continuously in small pixel steps between rows.
Rows from the previous and next order/pattern appear dimmed above and below the
current pattern, so looping songs and repeated patterns rotate seamlessly
through the center playhead instead of jumping at pattern boundaries. A soft
translucent red playhead band stays centered while rows pass through it; row
numbers blend toward yellow and every cell column (note, instrument, volume and
effect) warms strongly toward pale golden-cream light as it overlaps the band,
while rows outside the band are dimmed 20% during playback so the active row
stands out clearly. Stopping restores full-brightness editing text, and the
highlight follows the grid smoothly without bouncing at row switches. Pausing
snaps the centered view to the exact paused row; when paused or stopped the row
number in the first column is highlighted yellow (the paused playhead row, or
the cursor row when stopped). Clicking an order or scrolling rows pauses follow;
press `Ctrl+F` to re-enable it.

---

## 4. Pattern editor basics (`F2`)

### Choosing a pattern to edit

- The Pattern screen header (tabs row) has a **`PAT xx v`** button. Click it to
  open a drop-down picker listing every pattern (`P00`, `P01`, …) with row and
  event counts plus the orders using it.
- Choose with the mouse, or `Up`/`Down`/`PgUp`/`PgDn`/`Home`/`End` + `Enter`;
  wheel scrolls, `Esc` or clicking outside closes.
- Choosing a pattern used by an order selects that order and edits it there
  (orders sharing the pattern edit the same data). Patterns not used by any
  order open directly for editing; `F6` plays the chosen pattern and `PAT WAV`
  exports it. Leaving the Pattern screen returns to the selected order's
  pattern.
- **`+ NEW`** adds a fresh empty pattern (and a new order for it after the
  selected order) and opens it for editing; undoable with `Ctrl+Z`.
- Tick one or more patterns with `Space` on the highlighted row or
  `Shift+click` (`[x]` marks appear; `Space`/`Shift+click` again unticks), then
  use **`DELETE N`**, `Delete` or `Backspace` to remove them. With nothing
  ticked, `DELETE`/`Delete` removes the highlighted pattern. Order slots whose
  primary pattern is deleted are removed with it (if every slot is removed the
  song keeps one order for the first remaining pattern), and Arranger lane
  overrides that borrowed a deleted pattern fall back to Primary. At least one
  pattern must remain, and deletion is undoable with `Ctrl+Z`.

### Entering notes

- **`Ctrl+Space`** toggles **EDIT** mode (step entry / pattern editing) and **JAZZ**
  mode (keys audition only). Plain **`Space`** toggles play/pause (starts the
  song from the beginning when stopped); **`Shift+Space`** restarts the current
  pattern from row 0 (or the armed `Loop?` selection from its first row).
  LoomTrak starts in **JAZZ** with **REC** off, so
  MIDI and piano keys only audition until you explicitly enable EDIT or REC.
- **EDIT vs REC — two distinct modes:**
  - **EDIT ON** (amber border, toolbar `EDIT ON`, status `EDIT`): when playback
    is stopped/paused, piano/MIDI keys step-enter at the cursor and advance by
    the edit step. **While playback is running, EDIT alone only auditions** —
    it never writes at the cursor during playback.
  - **REC ON** (red border, top-bar/toolbar `REC`, status `REC`): live recording.
    While playing, MIDI/keyboard notes are written at the **playing row** on the
    selected channel (regardless of cursor column). When stopped, REC waits for
    playback; if EDIT is also on, stop-step entry still works.
  - If EDIT is on during playback but REC is off, trying to play keys shows
    “Playback: keys audition only - press REC to record live”. Press Ctrl+Space or
    the toolbar `EDIT` button to leave EDIT; press `Ctrl+R`, `REC`, or the
    Launchkey Record button to arm live recording.
- Piano rows:
  - lower octave: `Z S X D C V G B H N J M`
  - upper octave: `Q 2 W 3 E R 5 T 6 Y 7 U`
- Number row keys plus `2`, `3`, `5`, `6`, `7` are the upper-row sharps.
- `1` or `` ` `` writes **OFF** (note off). `Backspace` also writes note off.
- `[` / `]` (or `-` / `=`) change octave; the current octave is shown in the
  status bar. Notes beyond the 96-note XM range are skipped.
- In EDIT mode while stopped, note entry writes the current instrument number
  and advances by the current **edit step** (see below; default 1 row). While
  playing, use REC to record at the playhead instead.

### Click audition with FX (stopped or paused)

When playback is **stopped or paused**, left-click any pattern cell to hear
that channel's note through the normal playback engine. The cell's volume
column, effect/parameter (arpeggio, vibrato, slides, panning, retrigger,
delayed notes, sample offset, ...), instrument volume/panning envelopes,
auto-vibrato and mixer levels all apply. The clicked row is held so its
effects keep evolving without retriggering the note or advancing the pattern,
and only the clicked channel is audible. The preview stops itself after about
1.3 seconds; clicking another note switches to it, clicking an empty or
effect-only cell stops it, and switching tabs or starting playback ends it.
Auditioning while a song or pattern is paused is temporary, but while paused
the selected row becomes the resume position: clicking another row (or moving
the cursor with the arrow keys or clicking a row number) moves the paused
transport to that row, so when the preview ends or Space/PAUSE is pressed,
playback continues from that row instead of the row where it was paused.
The paused order and pattern are kept (a row clicked in another pattern only
auditions while the paused pattern stays put).
Missing instrument numbers inherit the channel's last instrument above the row
(or the selected sidebar instrument); tone portamento glides from the previous
note in the channel. Clicking a cell while the song/pattern is actively playing
only moves the cursor/selection — it never interrupts playback.

### Edit step (Renoise-style note spacing)

- **`Ctrl+1`–`Ctrl+9`** set the edit step directly to 1–9 rows; **`Ctrl+0`**
  sets it to 0 (the cursor stays on the same row, handy for overdubbing).
- **`Ctrl+-`** / **`Ctrl+=`** decrease/increase the edit step (range 0–64).
- The status bar shows `STEPn`, and every note or note-off entry – from the
  computer keyboard or MIDI – advances the cursor by that many rows.
- Example: press `Ctrl+4` and enter notes to place them every 4th row; press
  `Ctrl+0` to stack/overwrite the same row, then `Ctrl+1` to return to single
  stepping. FX Assist `Shift+Enter` also advances by the edit step (at least
  one row).

### Live recording while playing (`REC`)

- Click the top-bar **`REC`** button or press **`Ctrl+R`** to arm live
  recording (the Pattern grid gets a red border and the status bar shows
  `REC`). REC stays armed until toggled off.
- Start playback with `F5` (song), `F6` (pattern loop) or `F7` (from cursor)
  and play notes on a MIDI keyboard or the computer piano keys. Each note is
  written on the selected channel (`Tab` / cursor channel) at the currently
  playing pattern and row, using the selected instrument. Recording is row
  quantized, works even when the edit cursor is in another column, and does
  not move the edit cursor.
- When a recorded key is released, LoomTrak writes `OFF` at the release row if
  it is later than the note-on row and that cell is still empty. With the MIDI
  sustain pedal (CC64) held, the note-off is delayed until the pedal is
  released.
- Live recording only happens while playback is running on the Pattern screen;
  stopping playback clears held-note state, and every recorded note or note-off
  is undoable with `Ctrl+Z`. With REC off (or playback stopped), step editing
  works exactly as before.

### Pattern toolbar

The clickable strip directly under the pattern rows exposes the main editing
modes without remembering every shortcut:

```
[TOOLS] STEP [-] 1 [+] [WRAP] [REC] [CP:ALL] [CHORD] [MAJOR] [PLAY SEL] SEL 4x2
```

- **`TOOLS`** opens Pattern Tools (`Ctrl+P`).
- **`EDIT ON/OFF`** toggles step-edit mode (`Ctrl+Space`); amber means EDIT, red means REC.
- **`STEP -/+`** decreases/increases the edit step.
- **`WRAP`** toggles advancing into the next order/pattern at the row boundary
  (`Ctrl+W`).
- **`REC`** toggles live recording (`Ctrl+R`).
- **`CP:`** cycles the copy scope (`Ctrl+Shift+F`).
- **`CHORD`** toggles chord mode (`Ctrl+H`); the adjacent type button (e.g.
  `MAJOR`, `OCTAVE`) opens a drop-up list of all eight chord types above the
  toolbar (click a row, or `Up`/`Down` + `Enter`; `Esc` or clicking outside
  closes). `Ctrl+Shift+H` still cycles quickly.
- Selecting a block frames it in white (yellow while armed) and shows a
  **`Loop?`** checkbox at the bottom-right of the frame. Tick it and press
  **`F5`** to play just that selected region in a loop; only the selected
  channels are audible (unselected channels stay silent). Clicking or dragging
  the hexadecimal row numbers on the left selects whole lines across **all
  channels**; the same `Loop?` + `F5` then loops those selected rows with every
  channel audible. Click the checkbox again to return `F5` to normal song
  playback; unchecking while that selection loop is playing stops it
  immediately. Clearing the selection also resets `Loop?` and stops its loop.
- Next to `Loop?` on the selection frame are **`▼` / `▲` transpose buttons**:
  they transpose every note in the selection down/up by one **scale step**
  when `LOCK` is on (keeping notes in the selected scale), or ±1 semitone
  when `LOCK` is off. **Shift+click** on `▼`/`▲` transposes by a whole
  **octave** (±12 semitones), still kept in the scale while `LOCK` is on.
- **`PLAY SEL`** or **right-click inside the pattern grid** loop-previews only
  the selected rows and channels and **automatically ticks `Loop?`** so the
  frame turns yellow and `F5`/`Space` keep looping the same block (block
  selections filter other channels from the audio; row-number line selections
  include all channels; `F8`/STOP ends playback but leaves `Loop?` armed until
  you untick it or clear the selection). **`SEL`** shows the current selection
  size (or `SEL --`).

### Pattern Tools (`Ctrl+P`)

Select a block with `Shift+Arrows` or by dragging the mouse across cells (Pattern Tools operate on the selection),
then press **`Ctrl+P`** or click **`TOOLS`**. Choose a tool with `Up`/`Down`
(or click it), switch controls with `Tab`, adjust with `Left`/`Right` (or the
`-`/`+` buttons), and press `Enter` to apply. `Esc` closes. Every apply is a
single undo step.

| Tool | What it does |
|---|---|
| **FILL DOWN** | Treats the selected rows as a tile and repeats it downward through `End row` (default: pattern end). |
| **REVERSE** | Reverses the selected rows vertically in each selected channel. |
| **FADE OUT** | Writes a linear set-volume fade from the top cell's volume (or 64) down to 0 across the selection. |
| **FADE IN** | Writes a linear set-volume fade from 0 up to the bottom cell's volume (or 64). |
| **ECHO** | Repeats selected non-empty cells after the selection with `Offset` rows (default: selection height), `Copies` (default 3) and `Decay` (default 50%) applied to set-volume each repeat. |
| **LOG INTERP** | Logarithmic volume interpolation between matching set-volume endpoints (same rules as `Ctrl+E`, effects interpolate linearly). |
| **HUMANIZE** | Seeded deterministic feel: jitter velocity ±`Velocity jitter`, add `EDx` note-delay jitter (`Timing delay` ticks) and spread pan ±`Pan jitter` with `8xx` when the effect column is free. |
| **GROOVE** | Rule-based groove: delay odd rows (`Swing delay` ticks, `EDx`), boost rows every `Accent every` at `Accent offset` by `Accent boost`, and lower `Ghost every` rows (with `Ghost offset`/`Ghost velocity`). |

Tools need a block selection; applying without one shows an inline message in
the dialog and keeps it open.

### Pattern wrap (`Ctrl+W` / `WRAP`)

When note or note-off entry with the edit step reaches past the last row:

- **WRAP off** (default) — the cursor returns to row 0 of the current pattern.
- **WRAP on** — the cursor continues into the next order/pattern at the exact
  row offset (including multi-row edit steps). At the last order it wraps within
  the current pattern.

### Chord mode (`Ctrl+H` / `CHORD`)

XM channels are monophonic, so chord mode spreads a chord across the current
channel and the following channels. Enable **`CHORD`** (`Ctrl+H`) and choose
the type from the type button's drop-up menu or cycle with **`Ctrl+Shift+H`**:

`MAJOR`, `MINOR`, `DIM`, `SUS4`, `SUS2`, `MIN7`, `MAJ7`, `OCTAVE`.

- Piano-key and MIDI step entry writes the root on the cursor channel and the
  remaining intervals on the next channels (notes outside C-0..B-7 are skipped;
  entry stops at the last module channel).
- Note-off entry (`1` / `` ` `` / `Backspace`) writes `OFF` across the same
  chord channels.
- Live recording writes chords across channels too and writes `OFF` on all of
  those channels when the key is released (respecting sustain).
- Chord writes are a single undo step and do not disturb volume/effect columns.

### Novation Launchkey Mini

LoomTrak auto-detects Launchkey Mini MK3 ports (names containing
`Launchkey`/`LAUNCHKEY`) and configures the DAW port for DAW mode with Session
pads and Pan pot mode. The status bar shows `Launchkey ready`.

!!! info "Full MIDI & Launchkey reference"
    See [MIDI Keyboard & Launchkey Mini MK3](MIDI_AND_LAUNCHKEY.md) for all
    supported MIDI messages, recording/sustain rules, pad layouts, LED color
    tables, knob formulas, Shift modifiers and troubleshooting.

| Launchkey control | LoomTrak action |
|---|---|
| **Play** | Start from the cursor order/row; while playing, press again to stop. While paused it resumes. |
| **Shift + Play** | Loop the current pattern (`F6`). |
| **Record** | Arm live recording; if stopped, also starts the pattern loop. Press again to disarm (playback continues). |
| **Shift** | Modifies Play and Shift+Arp/Fixed Chord buttons. |
| **>` Scene Launch** | Loop the current pattern; on the Jam screen launches the selected clip. |
| **Stop/Solo/Mute** | Cycles the bottom pad row: `CLIPS` → `STOP` → `SOLO` → `MUTE` → `CLIPS`. |
| **Shift + Arp** (Track left) | Previous channel. |
| **Shift + Fixed Chord** (Track right) | Next channel. |
| **Arp / Fixed Chord / Transpose / Octave** | Hardware-side functions: their generated/transposed notes arrive as normal MIDI notes, so preview, step entry and live recording work. |

Pad LED feedback (Session layout, static colors):

- **Top row:** blue = channel unmuted, yellow = muted (channels beyond the
  song's channel count stay off). Mute state updates from both the keyboard and
  the pads.
- **Bottom row:**
  - `CLIPS`: orange = selected order, green = playing Jam clip, yellow = queued
    Jam clip, cyan = existing order, off = no order.
  - `STOP`: red for existing channels.
  - `SOLO`: blue on soloed channels, off otherwise.
  - `MUTE`: yellow on muted channels, blue on unmuted channels.
- **Drum layout:** idle pads are blue, orange while EDIT is on, red while REC is
  armed, and held pads light green. Custom layouts leave the device LEDs alone.
- LEDs are refreshed automatically as mute/solo/order/playback/pad-layout state
  changes.

Pads (Session layout, default):

- **Top row (8 pads)** — toggle **mute** on channels 1–8.
- **Bottom row (8 pads)** — depends on the Stop/Solo/Mute mode:
  - `CLIPS`: launch/queue Jam clips on the current Jam page (orders page*40 + 1–8).
  - `STOP`: immediately stop the sounding voice on that channel.
  - `SOLO`: toggle solo on that channel.
  - `MUTE`: toggle mute on that channel.
- To play drums/notes with the pads, hold **Shift + Drum pad** on the
  Launchkey to switch it to Drum layout (pads send notes 36–51 on channel 10).
  LoomTrak tracks the reported pad layout; Drum and Custom pads play and record
  as normal MIDI notes.

Knobs (CC 21–28; absolute 0–127):

| Knob | Controls | Range |
|---|---|---|
| 1 | **Tempo** (live BPM) | 40–240 BPM |
| 2 | **Swing** (live row-pair swing; 50 = straight) | 20–80% |
| 3 | **Speed** (ticks per row, live) | 1–31 |
| 4 | **Global volume** (XM song global; `Shift` = **Master volume**) | 0–64 (`Shift`: 0–200%) |
| 5 | **Edit step** | 0–64 rows |
| 6 | **Instrument** | 1–128 |
| 7 | **Channel** (pattern cursor channel; `Shift` = selected channel's **mixer volume**) | 1–channels (`Shift`: 0–200%) |
| 8 | **Order** (selected pattern order) | all orders |

Each knob movement shows its value in the status bar. Swing and global volume
are live performance values; Tempo and Speed also update the song header.
Hold Launchkey **Shift** while turning knob 4 to set Master volume, or knob 7
to set the selected channel's mixer fader without changing channels. On-screen,
the sidebar Mixer provides the same faders and a MSTR strip. Standalone Play
Start/Stop real-time messages (firmware 1.2+) are handled too.

### Moving and editing

| Key | Action |
|---|---|
| Arrows | Move cursor/cell; Left/Right walks note → instrument → volume → effect digits |
| `Tab` / `Shift+Tab` | Next / previous channel (wraps) |
| `PgUp` / `PgDn` | Jump 16 rows |
| `Home` / `End` | First / last row |
| `Insert` | Insert a blank row at the cursor in the current channel, shifting rows below down (EDIT mode) |
| `Delete` | Clear cell, or the selected block if a selection exists |
| `Shift+Delete` | Delete the cursor row in the current channel, shifting rows below up (EDIT mode) |
| `Ctrl+1`–`Ctrl+9` / `Ctrl+0` | Set edit step 1–9 / 0 rows |
| `Ctrl+-` / `Ctrl+=` | Decrease / increase edit step (0–64) |
| `Ctrl+R` or top-bar `REC` | Arm / disarm live recording while playing (red border) |
| `Ctrl+Space` or toolbar `EDIT` | Toggle EDIT (amber border, stopped step entry) / JAZZ (audition) |
| `Ctrl+P` or `TOOLS` button | Open Pattern Tools (fill, reverse, fade, echo, log interp, humanize, groove) |
| `Ctrl+W` or `WRAP` button | Toggle pattern wrap into next order/pattern |
| `Ctrl+H` / `Ctrl+Shift+H` | Toggle chord mode / cycle chord type |
| `Ctrl+Shift+C` / `Ctrl+Shift+X` / `Ctrl+Shift+V` | Copy / cut / paste the whole current track |
| `Ctrl+Shift+F` | Cycle copy scope: `ALL` → `NOTE+INS` → `NOTE` |
| Hex `0-9 A-F` | Edit instrument, volume-range digits, effect parameter digits |
| Effect letters (`0-9 A-H K L P R T X` + SID `Y`/`Z`) | Write effect command in the effect column |
| `Ctrl+Space` | Toggle EDIT/JAZZ |

**SID automation effects:** when a channel plays a ChipTune/SID instrument,
`Yxx` sets the SID pulse width to `xx` percent and `Zxx` sets filter cutoff to
`xx × 8` (`FF` restores the patch value). These are LoomTrak-only effects
available by typing `Y`/`Z` in the effect column or via FX Assist's SID
category; `.loomtrak` keeps them, XM/MOD export bakes the instrument patch
(XM/MOD cannot carry the row automation), and WAV export renders them live.

In the volume column, `0`–`4` followed by a hex digit sets volume `00`–`40`.
Command letters are also accepted there: `D/U` volume slide, `F/G` fine volume
slide, `S/W` vibrato speed/depth, `P` panning, `L/R` pan slide, `T` tone
portamento, `V` set volume.

### Channel scrollbar

The pattern shows 8 channels × 34 rows (odd-numbered lanes such as CH01/CH03
use a darker background than even-numbered lanes CH02/CH04, so columns are
easier to follow; every fourth row has a subtle full-row background band, with
row 0/16 bar rows slightly stronger, matching the highlighted row numbers), a
clickable toolbar strip, then a horizontal channel bar:

```
< CH 01-08/16 [========thumb========] >
```

- Click `<` / `>` to step one channel.
- Click the track to jump to that area.
- Drag the thumb.
- Swipe horizontally (trackpad/wheel) over the pattern grid.
- Scrolling moves the cursor into the visible window. `Tab` and `Shift+Tab`
  still cycle every channel.

### Channel groups (`.loomtrak` projects)

![Pattern editor with channel and instrument groups](../assets/screenshots/groups.png)

Generic, non-destructive **channel groups** organize contiguous Pattern-editor
channels into named, collapsible groups (for example `DRUMS` over CH02–CH05).
They are view/organisation metadata only — not extra channels, instruments or
mixer buses.

- **Create:** select a block spanning the channels (mouse drag or
  `Shift+Left/Right`) and press **`Ctrl+G`**; with no selection it groups the
  cursor channel. The default name is `GROUP 1`, `GROUP 2`, …; creating a group
  that overlaps an existing one asks you to ungroup first.
- **Group banner:** an expanded group takes **no column of its own**; its
  channels stay side by side (all 8 visible slots stay usable) and a coloured
  banner (`v NAME`) spans the group above their channel headers. Collapsed
  groups show a single header lane (`> NAME`) and hide their channels. Clicking
  the banner or header selects the group; clicking the arrow toggles
  collapse/expand. **Shift+click** the title toggles mute for every member
  channel (mutes all members, or unmutes them all when every member is muted).
- **Visuals & activity:** groups cycle accent colours (cyan, green, magenta,
  amber). Expanded member headers get a matching tint and left stripe, member
  lanes are tinted with the group accent, and accent rails bracket the group's
  edges. The banner carries a 5-segment meter (lit by the aggregate level of
  the group's unmuted members while playing); a collapsed group lane keeps its
  vertical segmented LED track.
- **When a group header is selected:** `Enter` toggles collapse/expand,
  `R` opens the rename prompt, `Delete`/`Backspace` ungroups (the channels and
  their pattern data stay), and `Esc` clears the selection. `Ctrl+Shift+G`
  toggles the selected group or the group under the cursor from anywhere.
- **Editing:** only visible channel lanes are drawn, clickable or editable.
  Collapsing moves the cursor out of hidden channels, clears selections that
  intersect the group, and `Tab`/arrows skip hidden channels; all channels
  collapsed blocks editing until a group is expanded.
- **Scrolling:** the horizontal channel bar scrolls **lanes** when groups exist
  (shown as `LN 01-08/15`), including collapsed group headers and ungrouped
  channels.
- **Persistence:** groups (names, ranges, collapsed state) are stored in
  `.loomtrak` projects; XM/MOD export ignores them and opening XM/MOD starts
  ungrouped. Group create/remove/rename join the undo history; collapse is a
  view state. First version covers contiguous channels and deliberately has no
  group mixer controls.

### Blocks, copy/paste, transpose and undo

- **Mouse drag** — press the left button on a pattern cell and drag across
  rows/channels to select a rectangular block; release to keep it (a single
  click just moves the cursor). Dragging up/left works too, `Shift+click`
  extends from the current anchor, and dragging above/below the grid
  auto-scrolls while extending the block to the edge row. Click a **channel
  header** (`CH01`…) to select that channel's whole track (Shift+click still
  toggles mute). A muted channel's header shows **`MUTE`** in red and a soloed
  channel shows **`SOLO`** in yellow in place of its VU meter. The status bar
  confirms the block/track size and the selection is ready for
  `Ctrl+C`/`Ctrl+X`, Delete or Pattern Tools.
- **`Shift+Arrows`**, **`Shift+PgUp/PgDn`**, **`Shift+Home/End`** extend a
  rectangular selection; **`Shift+Left/Right`** extend by channels.
- **`Ctrl+C` / `Ctrl+X` / `Ctrl+V`** copy / cut / paste whole cells (note,
  instrument, volume, effect + parameter). Paste anchors at the cursor cell and
  clips to pattern bounds.
- **`Ctrl+Shift+C` / `Ctrl+Shift+X` / `Ctrl+Shift+V`** copy / cut / paste the
  **whole current track** (all rows of the current channel). Whole-track paste
  anchors at row 0 of the destination channel and clips to pattern bounds.
- **`Ctrl+Shift+F`** cycles the **copy scope** (also shown as `CP:...` in the
  status bar and Inspector):
  - `ALL` — note, instrument, volume, effect + parameter (default);
  - `NOTE+INS` — note and instrument only; target volume/effect are preserved;
  - `NOTE` — note column only; target instrument/volume/effect are preserved.
  The scope is captured when copying and applies to both block and whole-track
  copy/cut/paste. Cut clears only the fields in scope (e.g. `NOTE` cut clears
  the note while leaving the track's instrument/volume/fx intact).
- **`Ctrl+A`** selects the entire pattern.
- **`Ctrl+E`** interpolates set-volume cells or matching effect parameters
  across the first and last selected rows (needs at least two rows).
- **`Ctrl+Shift+Up/Down`** transposes selected notes ±1 semitone (or ±1
  **scale step** while `LOCK` is on, keeping notes in the selected scale);
  **`Ctrl+Shift+PgUp/PgDn`** transposes ±12. With no selection, the whole
  pattern is transposed; notes are clamped to the valid range.
- **`Ctrl+Shift+U`** clones / makes the current pattern unique (copies the
  current pattern into a new slot and points the active order at it).
- **`Ctrl+Enter`** jumps directly to the instrument number under the cursor
  (works in both Pattern and GRID).
- **Global undo/redo** — **`Ctrl+Z`** / **`Ctrl+Y`** (or **`Ctrl+Shift+Z`** to redo) and the **UNDO**/**REDO** buttons in the sidebar Inspector (also on the Pattern toolbar) undo/redo every edit: pattern cells, blocks, tools, live recording, envelopes, sample map, numeric fields, sample operations (normalize/reverse/crop/fade/trim/slice/loop/stereo), sample add/delete/duplicate/import/move, audio recording and render-to-sample,  instrument new/duplicate, Sound Lab Create/Apply/Add, Starter Kit, orders, arranger lanes/To Pat, song settings, renames and engine toggle. One mouse drag, sample-map paint drag or numeric-field typing session is a single undo step, and the status shows what changed (e.g. `Undo: reverse sample`, `Redo: map all notes`).

---

## 5. FX Assist — effects without typing hex (`Enter`)

Put the cursor on any cell and press **`Enter`** (FX Assist edits the cell's
effect column and remembers the cell's target even if playback follow moves the
screen).

| Control | Action |
|---|---|
| Effect list | 40 effects: 38 XM commands (base + `E1`–`EE` and `X1`/`X2`) plus SID `Yxx` pulse width / `Zxx` filter cutoff, grouped by colour |
| `Up`/`Down`, `PgUp`/`PgDn`, `Home`/`End` | Choose effect |
| `Tab` / `Shift+Tab` | Switch between the two parameter controls |
| `Left`/`Right` (or `-`/`=`) | Step active control |
| `1`–`5` | Quick values 0 / 25% / 50% / 75% / MAX |
| Sliders | Click or drag; mouse wheel over a slider adjusts it |
| Chips / Quick Presets | One-click values (e.g., Major/Minor/Octave arps, Vibrato presets, pan positions, volume levels, BPM 125/150) |
| `Enter` | Insert effect and close |
| `Shift+Enter` | Insert, advance one row and keep FX Assist open |
| `Esc` | Cancel |
| **CLEAR FX** | Remove the effect from the cell (undoable) |

FX Assist chooses human-friendly controls:

- `0` Arpeggio → X/Y semitone offsets
- `1`/`2`/`3` → slide/tone-porta speed
- `4`/`7` → Vibrato/Tremolo speed and depth
- `8` → Panning with L/C/R readout
- `9` → sample offset in ×256-frame steps
- `A`/`H`/`P` → volume/global/pan slide up-right vs down-left
- `B` → order, `C`/`G` → volume 0–64, `D` → decimal row (written as BCD `D32`)
- `F` → auto-detects **Speed 1–31** vs **BPM 32–255**
- `E1`–`EE` / `X1`/`X2` → fixed subcommand with only the nibble exposed
- `K` → tick, `L` → envelope position, `R`/`T` → two-nibble controls

The panel shows the resulting 3-character cell FX, target pattern/row/channel
and a plain-English summary before you commit. Every insert pushes an undo
snapshot.

---

## 6. Instruments, layers and sample editor (`F3`)

### Instrument editor

- **Screen layout:** F3 opens with a full-width **instrument bar** at the top
  (instrument number `INS xx/80`, `<`/`>` arrows, name, **Rename INS**, **New
  INS**, **Dup INS** and **Starter Kit**), a left **INSTRUMENT** panel with
  **ENVELOPE** and **MAP** tabs, a right **layer workspace** (16-slot vertical
  **LAYERS** list, action toolbar and adaptive **layer inspector**), and the
  **LAYER PREVIEW** strip at the bottom. `PgUp`/`PgDn` switch the ENVELOPE and
  MAP tabs; the instrument bar controls stay separate from layer editing.
- 128 instrument slots (displayed in hex `01`–`80`); `Ctrl+Up/Down`, the
  instrument bar `<` / `>` buttons, or clicking/wheeling the sidebar
  **INSTRUMENTS** list change instrument; clicking a sidebar instrument row
  selects it and previews its C-4 mapped sample (or first non-empty sample);
  double-clicking the row jumps straight to sound editing (Sound Lab / Sample
  editor / New Layer chooser / F3 layer hub), while right-clicking the row
  opens the rename prompt. **Rename INS** in the instrument bar also sets the
  instrument name. The
  sidebar list shows instrument names (falling back to the first sample name)
  and sample counts.
- **Preview:** with no numeric field active, play the piano keys
  (`Z S X D C V G B H N J M` / `Q 2 W 3 E R 5 T 6 Y 7 U`, octave with `[`/`]`)
  to audition the selected instrument. Volume/panning envelopes and
  auto-vibrato apply to the preview; fade-out runs after key-off during
  playback. In the Sample child editor the keys preview the selected sample directly.
- **Live sample preview (bottom panel):** `F3`'s **LAYER PREVIEW** shows the
  selected sample with a shaded loop region, subtle grid, two-tone waveform,
  frame/loop readout and a **yellow playhead**. **LMB click or drag on the
  waveform moves the playhead** (clamped to the sample; while a preview is
  playing it seeks live and keeps playing, otherwise it only moves the paused
  needle). **Space** or **PLAY/PAUSE [Space]** toggles play/pause from the
  playhead at C-4; pausing leaves the needle in place and Space resumes from
  there. The button shows **PAUSE [Space]** while sounding and live
  frame/percentage. Looped samples wrap/bounce the playhead inside the loop
  range. Piano-key/MIDI previews also move the playhead when they sound the
  displayed sample.
- **MIDI keyboard:** all available MIDI input ports are scanned and opened at
  startup. If you connect a keyboard later, click **`RESCAN`** in the top bar or
  press **`Ctrl+Shift+R`** to close and reopen all ports (Launchkey DAW mode is
  re-applied automatically; use `--no-midi` to disable MIDI). Play
  notes to audition the selected instrument/sample. With
  Pattern EDIT on, the cursor in the note column, and playback stopped/paused,
  MIDI notes are step-recorded and advance by the edit step. During playback
  only **REC** (`Ctrl+R`) writes notes (live at the playing row);
  EDIT without REC just auditions. The sustain pedal (CC64) holds released notes
  and delays live note-offs.
- **Envelopes (ENVELOPE tab):** `VOL` / `PAN` select the envelope; click the
  graph to add a point (envelope switches on), drag points to move them, and
  `Delete` or right-click removes a point (two points minimum). `ON`, `SUS`,
  `LOOP` toggle flags. With no field selected, `Shift+V`/`Shift+P` select the
  envelope and `Shift+E`/`Shift+S`/`Shift+L` toggle On/Sustain/Loop. Numeric
  fields below the graph edit sustain/loop points, fadeout, and vibrato
  type/sweep/depth/rate; `PTS` shows the active point count.
- **Sample map (MAP tab):** open the MAP tab with `PgUp`/`PgDn` or by clicking
  it; the 8 octave rows (C-0..B-7) × 12 semitone columns of framed cells show
  the layer slot in hex for that note (yellow digits and a brighter frame mark
  the selected layer, a subtle blue frame marks other mapped notes, and unmapped
  cells stay dim). Click a cell to cycle `00 → 01 → …`, press and drag across
  cells to **paint** the currently selected layer, or click **`MAP ALL`** to
  assign all 96 notes to the selected layer in one step. Adding a first sample
  to an empty instrument maps all notes automatically; adding a second/later
  sample keeps the existing map and reminds you to assign notes (F3 piano/MIDI
  keys follow this map; the Sample child editor previews the selected sample
  directly).
- **Layer list & toolbar (`LAYERS (n/16)`):** an instrument can mix up to 16
  layers of different types — audio samples (WAV/MP3/FLAC) plus generated
  **Synth**, **Drum**, **FX**, live **SID** and **LOOM3** layers. The vertical
  rack shows each layer with its type badge (`AU`, `SY`, `DR`, `FX`, `SD`,
  `L3`) and all 16 slots. Click a layer row to select and preview it;
  **double-click** (or press `Enter`) to open its editor:
  - Synth/Drum/FX/SID/LOOM3 layers reopen the Sound Lab parameter/preview
    dialog (with the layer's engine locked; Space, piano keys and MIDI audition the layer).
  - The preview strip's **EDIT [Enter]** button (or `Enter` / double-click)
    opens the selected layer's editor too: audio layers go to the Sample child
    editor, generated/SID layers to Sound Lab.
  - Audio layers open the **Sample child editor** with waveform selection,
    loop lane, normalize/reverse/crop/silence/fades/amp, loop/bits fields and
    live preview; stereo samples draw stacked cyan L / green R waveform lanes,
    show stereo RMS/correlation stats and add **Mono**, **Swap**, **To M/S**,
    **To L/R**, **Narrow** and **Widen** mid/side tools. **BACK [F3]** (or the
    F3 tab/key) returns to `LAYERS`.
  The toolbar under the rack offers **New** (choose Synth, Drum, FX, SID or
  LOOM3 in the New Layer dialog, or **RECORD (6/R)** to capture mic/line-in as
  a new layer in the current instrument with Slice After armed), **Import**
  (audio layers), **Record** (open the Record Audio dialog), **Name** (rename
  the selected layer), **Dup Layer** (duplicate the selected layer), **Delete**
  (remove it) and **To New INS** (move the selected layer into a new
  instrument, mapped to all notes). `New INS`, `Dup INS` and `Starter Kit` live
  in the top instrument bar. All are undoable.
- **Adaptive layer inspector:** the panel to the right of the layer rack changes
  with the selected layer. Audio layers show **VOL**, **FIN**, **PAN**, **REL**,
  **LOOP**, **START**, **LEN**, **BITS** and **FRAMES**, with a highlighted
  **EDIT SAMPLE [Enter]** button. Generated/SID/LOOM3 layers show **MODEL** and
  key patch controls (waveform, pulse width, attack, cutoff, etc.), the same
  mix/loop fields, and **EDIT PATCH [Enter]** which opens Sound Lab. An empty
  instrument shows a **NEW LAYER** button in the inspector.
- **Starter Kit:** click **`Starter Kit`** in the F3 instrument bar (or Sample
  child header) to open a scrollable picker of the 28 built-in procedural
  sounds. The list shows 20 rows at a time with a vertical scrollbar; use the
  mouse wheel, scrollbar, or `Up`/`Down`/`Home`/`End` to move the selection.
  Clicking a row or moving the selection **previews** the sound only (no layer
  is added); press **`ADD LAYER [Enter]`** or `Enter` to add it as an **audio
  layer** to the current instrument. **`PREVIEW [Space]`** replays the selected
  sound; `Esc`/**CLOSE** closes and stops the preview (repeat to layer more;
  16-layer limit). The Add Instrument dialog keeps a separate **Starter Kit –
  28 instruments** option to populate slots 01–28. The 28 sounds are:
  - *Drums (01–12):* Kick Tight, Kick Deep, Snare, Clap, Rimshot, Closed Hat,
    Open Hat, Ride, Crash, Tom Low, Tom Mid, Tom High
  - *Bass (13–16):* Sub Bass, Saw Bass, Square Bass, Acid Bass
  - *Leads (17–20):* Pulse Lead, Saw Lead, Square Lead, Chip Lead
  - *Pads/keys (21–25):* Warm Pad, String Pad, Organ, Bell, Pluck
  - *FX (26–28):* Riser, Downlifter, Impact

  For the Add Instrument bank load on a fresh module it loads immediately; if
  any instrument already has samples or a name, a confirmation asks before
  replacing slots 01–28 (patterns, orders and instruments beyond 28 are kept).
  Instrument groups fully inside slots 01–28 are dropped and a group spanning
  past slot 28 is trimmed to the kept slots. All sounds are generated in code — no
  external audio assets. From a terminal, `loomtrak samplepack DIR` exports the
  same kit as WAV files matching each sample's channel layout (mono or stereo;
  the current kit is mono) plus a loadable `starter.xm`.
- **Sound Lab (`Ctrl+Shift+D`, New layer, or double-click a generated/SID/Loom3 layer):**

![Sound Lab with Loom3 rotary-knob faceplate and 10 presets](../assets/screenshots/soundlab.png)

  the
  context-aware **layer/instrument designer** with **74 presets across five engines**
  (14 Synth, 14 Drum, 12 FX, 24 SID, 10 Loom3); the browser shows only the active tab's type.
  All five engines share a retro pixel-art **rotary-knob faceplate**: drag any knob
  vertically or scroll the mouse wheel over it (keyboard `Tab`, `Left`/`Right`, `-`/`+`
  still work, `Shift` = 5×). **Loom3** updates the live preview sound smoothly while
  you turn knobs; its 15 rotary controls cover cutoff/resonance/env mod/decay/accent/
  drive plus pre-drive, filter attack, amp decay/release, glide time, key tracking,
  pulse width, sine sub and accent decay.
  It is also the editor opened by **New → Synth/Drum/FX/SID/LOOM3** and by
  double-clicking a generated, SID or Loom3 layer in F3 `LAYERS`.
  It is no longer an ambiguous Add/Replace sample dialog:
  - **New instrument:** select an empty slot (or use **Add Instrument → New
    Instrument in Sound Lab**, sidebar `+` → `L`). Choose **SYNTH / DRUM / FX /
    SID / LOOM3** tabs (each starts an `INIT` draft) or pick a preset, audition, then
    `Enter` / **CREATE INSTRUMENT Ixx** writes a new instrument into the free
    slot and selects it.
  - **Edit existing:** if the selected instrument is a live SID/Loom3 patch or the
    selected sample has a Sound Lab recipe, opening Sound Lab loads its exact
    parameters. Tweak and `Enter` / **APPLY TO Ixx/Sxx** updates it in place;
    `Shift+Enter` / **SAVE AS NEW** writes a free-slot copy; `Ctrl+Enter` /
    **ADD LAYER** appends the edited generated sound as another sample layer.
    The engine tab is locked while editing an existing source (use
    **NEW INSTRUMENT** to switch engines).
  - **Audio layers:** imported WAV/MP3/FLAC and Starter Kit layers have no
    generator recipe, so they open read-only with **SAMPLE EDITOR [Enter]**,
    **NEW INSTRUMENT [N]** and **ADD SAMPLE TO Ixx [A]** actions.

  Presets by engine:
  - *Synth (14):* Sub Sine, Saw Bass, Pulse Lead, Chip Square, Synth Pluck, Soft
    Bell, Warm Pad, Hollow Pad, Acid Bass, Organ, Brass Synth, Pluck Square,
    Glass Pluck, Deep Triangle
  - *Drum (14):* Kick, Snare, Clap, Hat, Tom, Kick Deep, Rimshot, Closed Hat,
    Open Hat, Ride, Crash, Tom High, Clave, Cowbell
  - *FX (12):* Riser, Downlifter, Noise Sweep, Laser, Whoosh, Reverse Swell,
    Siren, Alarm, Sub Drop, Radio Static, Zap, Air Burst
  - *ChipTune / SID (24):* SID Bass, SID Lead, SID Pad, SID Arp, SID Snare, SID
    Chip Hit, SID Sub Bass, SID Acid Bass, SID Pluck, SID Brass, SID Strings,
    SID Organ, SID Flute, SID Bell, SID Chime, SID Pulse Bass, SID Growl, SID
    Sweep Pad, SID Stab, SID Ring Lead, SID Sync Lead, SID Hi-Hat, SID Noise
    Perc, SID Chip Drum
  - *Loom3 (10):* Loom3 Classic, Loom3 Deep Sub, Loom3 Square, Loom3 Scream,
    Loom3 Hard Acid, Loom3 Liquid, Loom3 Sub Drive, Loom3 Slow Sweep,
    Loom3 Rubber Glide, Loom3 Bright Pluck (diode-ladder acid bass; supports
    `3xx` / vol `F0..FF` slide, `C38..C40` / vol `48..50` accent, `Yxx`
    resonance and `Zxx` cutoff automation)

  **Custom presets:** press `P` or click **SAVE PRESET** in the Sound Lab
  header, type a name (up to 22 chars; Enter saves, Esc cancels), and the
  current sound is written to the per-user `presets` file next to `theme` /
  `settings` (`~/.config/loomtrak/presets` on Linux). Saving with the same
  name replaces that preset. Custom presets appear after the built-ins for
  their engine, marked with `*` and green text; they work for new instruments,
  new layers and in-place edits. The preset list is scrollable with the mouse
  wheel, the scrollbar, or `Up`/`Down`/`PgUp`/`PgDn`/`Home`/`End`, so custom
  entries beyond 20 rows stay reachable.

  The left browser shows only presets matching the selected `SYNTH`, `DRUM`,
  `FX` or `SID` tab in a 20-row viewport matching the right panel height,
  scrollable with the wheel or scrollbar. Clicking a preset (or moving with
  `Up`/`Down`) selects it and previews it immediately; `Home`/`End` jump within
  the active bank. `Tab` / `Shift+Tab` selects parameters, `Left`/`Right` (or
  `-`/`+`, hold `Shift` for 5×) adjusts them, `Space` or MIDI/Launchkey
  previews, and the tracker piano keys (`Z S X D C V G B H N J M` and
  `Q 2 W 3 E R 5 T 6 Y 7 U`) play the current sound like in Pattern; release
  the keys to stop. `Shift+Up`/`Shift+Down` changes the preview octave. `Shift+R`
  reseeds noise (plain `R` is a piano key), `I` resets to INIT, and `Esc`
  closes and stops preview. The right inspector groups controls under section
  headings and
  shows a live waveform preview, frame count/loop badge, explicit target
  context (`NEW INSTRUMENT → Ixx`, `EDIT Ixx / Sxx`, `EDIT Ixx / SID`, or
  `AUDIO SAMPLE`) and inline errors.

  Parameters per model:
  - *Synth:* Waveform (Sine/Triangle/Saw/Square/Pulse), Loop ON (short looped
    waveform) or OFF (one-shot), Harmonics (1–16), Pulse Width (5–95%),
    Sub Mix, and for one-shots: Pitch Start/End (±24 semitones), Pitch Time,
    Attack, Decay, Length.
  - *Drum:* Pitch Start/End (Hz), Pitch Decay, Length, Body Decay, Noise Mix,
    Noise Decay, Noise Tone, Click, Seed.
  - *FX:* Duration, Start Hz, End Hz, Tone Mix, Noise Filter, Seed.
  - *ChipTune / SID:* authentic voice-level MOS 6581/8580 emulation (clean-room
    MIT `sidera` core): Waveform (TRI/SAW/SAW+TRI/PULSE/PULSE+TRI/PULSE+SAW/ALL/
    NOISE), Pulse Width, ADSR nibbles, Filter Cutoff/Resonance/Mode, Filter Env
    Amount/Decay, Ring Mod (triangle waveform), Sync, Mod Pitch (±48
    semitones for the internal modulator oscillator), PWM Rate/Depth LFO and
    Chip/Clock (6581/8580 PAL/NTSC). Space, piano keys and MIDI preview the live SID voice.
    Imported SID patches keep their `legato` pitch behaviour and ring/sync
    flags when edited and still play their hidden per-cell exact SID
    automation (including captured modulator frequencies from `SIDM`, plus
    ADSR and waveform/control changes from `SIDR`). Imported SID voices open as
    ordinary SID layers (editable in Sound Lab, stored as `SNDG` recipes); new
    instruments created through Sound Lab's legacy SID new-instrument path
    install a live patch (`SIDI` chunk) plus 16 baked 44.65 kHz multisamples for
    XM/MOD export/fallback; `.loomtrak` also keeps exact automation
    (`SIDA`/`SIDM`/`SIDR`); XM export uses baked multisamples and MOD export
    bakes one approximate C-4 sample.

  Synth/Drum/FX/SID layers are ordinary samples under the hood (live SID
  layers play through the SID engine at runtime), plus a `.loomtrak`-only
  generator recipe (`SNDG` chunk) so they reopen editable in mixed instruments.
  When adding a later sample layer to an instrument, the status reminds you to
  map notes via the **MAP** tab or **MAP ALL**. Create, Apply, Save As New, Add
  Layer/Add Sample and edits are undoable with the global undo/redo history.
- The bottom **LAYER PREVIEW** panel is a live audition view: **LMB click/drag on the waveform moves the playhead** (seeking live while playing, or moving the paused needle), and **Space**/**PLAY/PAUSE [Space]** toggles play/pause from the playhead. The loop region is shaded and the readout shows the frame/percent. The **SAMPLE STATS** strip in the Sample child editor lists frames/duration, peak/RMS/DC, zero crossings, loop and selection details; **BACK [F3]** returns to the `LAYERS` list.

### Instrument groups (INSTRUMENTS sidebar)

![Add Instrument chooser](../assets/screenshots/add-instrument.png)

Generic, non-destructive **instrument groups** organize contiguous instrument
slots in the sidebar (for example a `DRUMKIT` or `LEADS` group). They are view
metadata only — instruments, samples and channels are unchanged — and XM/MOD
export ignores them. The built-in **Neon Circuit** demo ships with three
expanded groups — `DRUMS` (01–04), `SYNTH` (05–07) and `ACCENTS` (08–09) — so
you can see them on first launch.

- **Add / remove instruments:** the INSTRUMENTS panel header **+** button
  opens the **Add Instrument** chooser:
  - **New blank instrument** selects the first empty slot (same as `New INS`;
    `Enter`/`N` in the dialog).
  - **Import audio as new instrument** selects an empty slot and opens the
    audio browser (WAV, MP3 or FLAC). Click a file to select it, Ctrl-click to
    toggle rows, Shift-click for a range, Space to toggle the current row and
    Ctrl+A to mark all audio files; Enter or **Import** creates one new
    instrument per marked file, mapped to all notes (`W`). Enable **`GROUP
    IMPORTED`** (`G`) to put the imported instruments into a sidebar instrument
    group named after the folder (contiguous free slots required; the whole
    import and group are one undo step).
  - **Drag and drop audio:** drag one or more `.wav`/`.wave`, `.mp3` or `.flac`
    files (or a folder of supported audio files) from Finder/File Explorer onto
    the LoomTrak window. MP3 uses pure-Rust `sori-mp3-dec`, FLAC uses pure-Rust
    `claxon` and WAV uses the local RIFF parser; stereo files import as true
    interleaved stereo samples (L/R untouched) and imported audio has no frame
    cap (XM/MOD exports truncate at 131,070 frames and downmix stereo; `.loomtrak`
    keeps the full audio). Files fill empty slots (the
    currently selected slot first if it is still empty, then free slots in
    order); each becomes a one-sample instrument mapped to all notes and named
    from its filename. Dropping multiple files opens a prompt: choose
    **`SEPARATELY`** (`S`/`Enter`) or **`GROUPED`** (`G`, also creates a sidebar
    instrument group named after the source folder); `Esc` cancels. A multi-file
    drop is a single undo step, and unsupported or corrupt files are listed in a
    dialog. Sample data is copied into the
    module and embedded in `.loomtrak` projects (stereo stays stereo; XM saves
    downmix), so the original
    audio files are not referenced and may be moved or deleted afterwards.
  - **Starter Kit** loads the 28-instrument procedural bank (confirm before
    replacing non-empty slots; `S`; overlapping sidebar groups are dropped or
    trimmed).
  - **New LOOM3 instrument** (`A`) opens a scrollable picker of all built-in and
    custom LOOM3 presets; clicking one (or `Enter`) creates a standalone Loom3
    instrument with that preset in a free slot (one undo step, no channels/GRID
    changes; use Sound Lab or the layer editor to tweak it afterwards).
  - **Default drum kits** (BOOM, PUNCH, LO-FI, ELECTRO, CRUNCH; keys `1`–`5`)
    render their ten kit instruments into free consecutive slots and add a
    sidebar instrument group only — no channels or GRID instruments are created; map
    them later from GRID setup. A duplicate kit name gets a ` 2` suffix.
  **-** clears the selected instrument(s) (confirm; undoable; pattern notes
  stay). `Del` does the same when the INSTRUMENTS list has focus (click the
  list on any screen, including Grid), or on the Instrument screen when no
  envelope point is selected. When an instrument-group header is selected
  instead, **`Del`** (with list focus) and the sidebar **`-`** button ungroup
  it immediately on any screen (instruments and their slots are kept; undoable,
  no confirmation). Clicking elsewhere clears list focus so Delete keeps its
  normal editor action. Empty slots report that there is nothing to remove.
- **Multi-select & delete:** **Shift+LMB** selects a contiguous range from the
  current anchor; **Ctrl+LMB** toggles individual rows to cherry-pick any set
  (a contiguous Ctrl-picked set still works with `Ctrl+G`). Selected rows are
  highlighted blue with the focused row yellow. Press **Del** (with list focus
  or on F3) or click **-** to remove every selected non-empty instrument after
  one confirmation; the whole removal is one undo step and pattern notes keep
  their instrument numbers. `Esc` clears the multi-selection.
- **Drag and drop:** drag an instrument row up or down to reorder slots. Drop
  on an upper/lower row half to insert before/after it; drop on a group header
  to append it to that group; drop inside another group to move it between
  groups; drop on an ungrouped row to remove it from its group. Group ranges
  stay contiguous and pattern/GRID instrument references are remapped so the
  song sounds unchanged. The move is one undo step; `Esc` cancels during drag.
- **Create:** Shift-click an instrument row to extend a contiguous range from
  the selected anchor (for example select 02, Shift-click 04 → 02–04), then
  press **`Ctrl+G`** on the Instrument screen (`F3`). Ctrl-click can also
  cherry-pick rows; a contiguous set groups, while a non-contiguous set reports
  that a contiguous selection is required. With no range it groups the selected
  instrument. A sidebar range also takes `Ctrl+G` priority on other screens.
  Creating a group overlapping an existing one asks you to ungroup first.
- **Header rows:** expanded groups show `v NAME` plus their hex slot range;
  collapsed groups show only `> NAME`. Click a header to select it, or click the
  arrow area to toggle collapse/expand. **Double-click the header name to rename
  the group directly from the INSTRUMENTS list on any screen.** With a header
  selected and the INSTRUMENTS list focused (click the header), **`Del`** or
  the sidebar **`-`** button ungroups it on any screen (instruments keep their
  slots; undoable); `Backspace` also ungroups on the Instrument screen (`F3`).
  On the Instrument screen, `Enter`/`Space` toggles and `R` renames; other
  screens keep their own Space/R editing keys. `Ctrl+Shift+G` toggles the
  selected group or the group at the selected instrument from any screen; `Esc`
  clears selection.
- **Visuals & navigation:** group headers and expanded member rows use a
  cycling accent colour and left stripe; expanded member rows are subtly
  tinted. Collapsed members are hidden and `Ctrl+Up/Down` plus sidebar wheel
  skip them. The panel title switches to `INSTRUMENTS LN …` lane numbering
  when groups exist.
- **Persistence:** groups (names, ranges, collapsed state) are stored as a
  trailing `IGRP` chunk in `.loomtrak` projects; create/remove/rename join the
  undo history and collapse is a view state. Instrument groups do **not**
  automatically create channel groups — instruments and channels stay
  independent in XM.

### Sample editor

- **Waveform workspace:** a tall waveform panel with a zoom toolbar (`-`,
  zoom label, `+`, `FIT`, `<`, `>`), a time ruler, the loop lane, selection
  lane and stacked L/R strain lanes. Zoom runs from 1× (fit whole sample) to
  64×; **wheel** scrolls a zoomed view, **Shift+Wheel** zooms around the view
  centre, `-`/`+` zoom, `0` fits, `[`/`]` scroll, and `FIT`/`<`/`>` are
  clickable. Selection and loop drags map through the zoomed window. The
  playhead is drawn in view or shown as an edge arrow when it leaves a zoomed
  window.
- Drag in the waveform body to select a range; the selection lane shows
  `start..end (frames)` and Delete clears it. Drag in the **loop lane** to set
  loop start/length directly (forward loop); handles show the loop and dragging
  in the zoomed view maps to the corresponding frames.
- Press **`PLAY [Space]`** in the Sample header or **`Space`** to start/pause
  previewing the selected sample at C-4; the waveform body shows a moving
  playhead while it sounds and keeps the paused playhead after Space. Space
  resumes from that position. Piano keys audition the selected sample at
  different pitches. Applying an edit while previewing restarts the preview
  from the beginning of the edited sample so you hear the result immediately.
- **Tabbed inspector:** the bottom panel has four tabs (click or `PgUp`/`PgDn`):
  - **EDIT** — `SLICE...` (highlighted), `Trim`, `Normalize`, `Reverse`,
    `Crop` (to selection), `Silence`, `Fade In`/`Fade Out`, `Amp+`/`Amp-`,
    `ClrSel`.
  - **LOOP / FX** — `Loop:` cycles Off → Forward → Ping-pong, `LoopSel` (loop
    from selection), `LoopOff`, `Bits:` 8/16, and stereo tools `Mono`, `Swap`,
    `To M/S`, `To L/R`, `Narrow`, `Widen`.
  - **PARAMS** — numeric fields for `VOL`, `FIN`, `PAN`, `REL`, `LOOP START`
    and `LOOP LENGTH` (click a field, type digits, Enter applies/Esc cancels).
  - **INFO** — frames, native duration, peak/RMS/DC, stereo correlation, zero
    crossings, loop, selection, view/zoom range and parameter summary.
- **Record (F3 layer toolbar, New Layer -> RECORD, or Sample header):** opens the **RECORD AUDIO** dialog
  immediately; the **New -> RECORD (6/R)** option in the New Layer chooser preselects
  **CURRENT INSTRUMENT** and keeps Slice After on so stopping adds the take as a new
  layer and opens the Slice planner defaulted to **SPLIT INTO LAYERS**. The dialog has a stream card, input-device list with `RESCAN`,
  live L/R level cards, time/frames card, destination buttons and a
  **SLICE AFTER** toggle (`S`, default **ON**). To record into a new instrument
  in a specific slot, first click an empty slot in the sidebar INSTRUMENTS list
  (or F3 **New INS** for the first empty slot), then click **Record** and keep
  the **NEW INSTRUMENT** destination; stopping the take creates the instrument
  there (or in the first empty slot if the selected instrument is not empty).
  Choosing **CURRENT INSTRUMENT** adds the take as another sample/layer to the
  selected instrument. Device
  scanning and opening the input stream run in the background (with a timeout,
  so an unresponsive audio-server route cannot freeze the app — pick a specific
  hardware input if the system default times out; on failure/timeout LoomTrak
  automatically falls back to the first real hardware input). Row 0 of the
  input list follows the system default; other rows list real host mics/line
  inputs (click or `Up`/`Down` to switch, `R` rescans; switching reopens the
  input without blocking the UI). The selected input device is remembered across
  dialog opens and app restarts; choosing System default clears it. The list
  scrolls with the mouse wheel and its vertical scrollbar can be
  clicked/dragged; ALSA plugin pseudo-devices and usbstream helper entries are
  hidden when real hardware capture devices exist. Live **L**/**R** meters,
  time and frame count update while recording is armed. `T` or the destination
  buttons choose **NEW INSTRUMENT** or **CURRENT INSTRUMENT**;
  `Enter`/`Space` or the big button starts and stops (the button reads
  `STOP & SLICE` when Slice After is ON). Stopping adds the take (stereo when
  the input has 2+ channels, first two channels kept, input rate folded into
  relative note/finetune), selects the new sample and closes — or opens the
  **SLICE SAMPLE** planner on that take immediately when Slice After is ON
  (a take shorter than 64 frames skips the planner). `Esc`/`CLOSE` discards a
  take in progress. Opening Record stops transport/previews so the mic does
  not pick up playback.
- **Render (header):** opens **RENDER TO SAMPLE**, an offline bounce at stereo
  44.1 kHz into a normal sample. Choose **PATTERN** (current pattern through
  the live mixer incl. mutes/solos), **CHANNEL** (`<`/`>` or `Up`/`Down` picks
  one channel; it is isolated regardless of mute/solo while its fader, pan and
  width are kept) or **SONG** (order list once with arranger lanes, capped at
  2:00). Pick **NEW INSTRUMENT** / **CURRENT INSTRUMENT**, toggle
  **NORMALIZE** (scales peak to 0.95 after the end fade; off keeps the mix
  level), then `Enter`/RENDER to add and select the sample or `Esc`/CANCEL.
- **Trim & Slice:** `Trim` strips leading/trailing silence (threshold relative
  to sample peak) and keeps or disables the loop appropriately. `Slice` opens
  the **SLICE SAMPLE** dialog with a waveform preview of the planned slice
  markers and these modes:
  - **TRANSIENT** — attacks from a 20 ms RMS detector; a continuous
    **`SENSITIVITY` rotary knob** from 1.0 to 9.0 in 0.1 steps (1.0 =
    strongest hits only, 5.0 = default, 9.0 = quiet hits too; drag vertically
    or use the mouse wheel, or `Left`/`Right` for ±0.1) and `MAX SLICES` 2–16
    (strongest attacks win). Fractional values interpolate the detector
    threshold smoothly.
  - **BEAT GRID** — slice every `1/16`, `1/8`, `1/4`, `1/2` or `1 BAR` using
    the song BPM and the sample's native rate (a tiny final remainder is
    absorbed into the last slice).
  - **EQUAL PARTS** — split the region into 2–16 equal pieces.
  - **MANUAL** — click the waveform to add a marker; click near an existing
    marker to remove it (the initial markers are seeded from the previous
    plan). Markers stay inside the region and at least 64 frames apart.
  **Slice audition & removal:** the numbered strip at the top of the waveform
  is a clickable slice bar — click a segment to select and hear that slice
  alone, or click a slice in the waveform in Transient/Grid/Equal modes.
  **Space** or **PLAY SLICES** plays every slice in order with a live
  playhead; clicking **STOP PREVIEW** (or changing the plan) stops. With a
  slice selected, press `Delete`/`Backspace` or click **REMOVE SLICE [Del]**
  (options row) to drop it from the plan immediately: the removed region is
  shaded/skipped, the remaining slices keep their original audio and are
  renumbered, and the destination summary updates (at least 2 slices must
  remain). Removals persist across option/destination toggles; changing a
  slicing parameter (mode, sensitivity, grid step, equal parts, region,
  zero-snap or manual markers) regenerates a fresh plan. In MANUAL mode body
  clicks add/remove markers and slice-bar clicks select/audition slices.
  Options: **REGION** switches between the waveform selection and whole sample
  (when a selection exists); **NORMALIZE** peaks each slice at 0.95;
  **ZERO-SNAP** nudges boundaries to nearby quiet frames; **EDGE FADE** applies
  a ~1.5 ms fade-in/out to prevent clicks. Destination **MERGED INSTRUMENT**
  creates one new instrument with up to 16 slices mapped from C-4 upward
  (pitch-compensated, stereo preserved). **INSTRUMENT GROUP** creates one
  instrument per slice in a contiguous sidebar group; **CREATE GRID** also
  builds a 16-step GRID over new channels from that group and jumps straight
  to the GRID screen ready to paint. **SPLIT INTO LAYERS** replaces the source
  layer with one layer per slice inside the same instrument (mapped from C-4
  upward; other layers are kept and remapped). The summary line shows the
  slice count, destination, slot/channel range, or the reason Apply is blocked
  (no transients, over 16 slices, not enough slots/layers/channels). `1`–`4`
  or `Tab` switch mode, `Left`/`Right` adjusts the active value (0.1 for
  sensitivity), the sensitivity knob also drags/wheels, `Up`/`Down` adjusts
  transient max slices, `R`/`N`/`Z`/`F` toggle options, `D` cycles the
  destination, `G` toggles CREATE GRID, `Space` previews slices,
  `Delete`/`Backspace` removes the selected slice, `Enter` applies and `Esc`
  cancels. One undo reverts instruments, layers, group and
  GRID together (for MERGED/GROUP the source sample is untouched; SPLIT INTO
  LAYERS reverses back to the original layers).
- The **INFO** inspector tab shows frames, duration, peak, RMS, DC offset,
  zero crossings, loop/selection info, view range and sample parameters;
  **SAMPLE INSPECTOR** tabs keep edit, loop/FX, parameter and stats tools in
  one place without crowding the waveform.
- `Ctrl+I` imports a WAV into the current instrument from anywhere.

---

## 6b. GRID step sequencer (`F4` / `Ctrl+Shift+B`)

![GRID setup: record/slice cards, target channels, existing grids, instrument groups, LOOM3 ACID preset panel, drum and SID kits](../assets/screenshots/grid-setup.png)

![GRID editor: colored instrument paint, NOTE/FX controls, PLAY page toggle, Loom3 ACC/SLD indicators](../assets/screenshots/grid-editor.png)

![LOOM3 ACID horizontal 16-step sequencer with live rotary knobs, PLAY L3, and CUT/RES lock bars](../assets/screenshots/loom3-acid.png)

![LOOM3 STEP four-page overview with PAGE 1-4 columns, accent/slide badges and active page 2 cursor](../assets/screenshots/grid-step-multipage.png)

![Pattern view with clickable L3 and GR GRID jump badges](../assets/screenshots/pattern-grid-badges.png)

**GRID** is a non-destructive 16-step drum/trigger **view over channel lines**
laid out like a tracker: instruments are columns left-to-right and time runs
top-to-bottom. Each column maps to one ordinary pattern channel, so GRID
patterns play, render to WAV and export to XM/MOD like any other tracker data —
no special playback engine. GRID never clears pattern data, rewrites channel
groups or resets arranger lanes when attached; existing notes in its channel
span simply show as lit steps. Multiple **GRID instruments** (one per source
instrument group/kit) can coexist over non-overlapping channel spans. Each grid
offers a right-click **SOUND PALETTE** popup of its column instruments as paint
colors plus an **OFF key-off** tile: hover a swatch to preview a sound, click
it to select that color, or click **OFF key-off** to paint key-off cells that
stop sustained SID/pad notes, then click or drag cells to paint — so one
channel can hold several instruments/colors. Steps carry per-step
velocity (XM volume column) and real notes, and a small rhythm toolkit
(Euclidean, random fill, rotate, flip, mirror, invert, duplicate) sketches and
varies patterns without leaving the grid. The **NOTE** button opens a visual
root/scale/octave picker with hover audition, scale snapping and **OFF**
key-off; **FX** / `Shift+Enter` opens FX Assist for the selected cell with a
non-destructive draft audio preview.

### Creating a GRID instrument

- Open **GRID** from the tab, **`F4`** (`F4 GRID` tab), or **`Ctrl+Shift+B`**.
- **Choose target channels:** above the lists, **TARGET CHANNELS** `< CHxx >`
  selects the start channel (`Left`/`Right` on setup; **AUTO** or `Home`
  resets). `AUTO` appends after the last channel; otherwise the chosen
  recording/sample, group or kit attaches to consecutive channels starting at
  the displayed `CHxx`. Attaching is **non-destructive**: existing pattern cells,
  channel groups and arranger lane overrides are left untouched, and existing
  notes in the span appear as GRID steps. When the span is free of existing
  channel groups, a collapsible channel group named after the GRID instrument
  is added so the channels appear grouped (and foldable) in Pattern view. A
  span that overlaps another GRID instrument is refused; spans past CH32 are
  refused. If the target runs past the current channel count, only the missing
  trailing channels are added empty. Everything is one undoable module change
  (recording insert and slice pass are separate undo steps).
- **From a new recording (`R`):** click the highlighted **RECORD AUDIO ->
  SLICE -> GRID** card (or press `R`). Record Audio opens in GRID mode: the
  take always creates a new instrument with **SLICE AFTER: ON** locked (the
  target/slice toggles explain they are fixed for GRID), and stopping the
  take opens the **Slice** planner over GRID setup with **INSTRUMENT GROUP**
  and **CREATE GRID** pre-selected and the target start channel applied.
  Remove unwanted slices with `Delete`/`REMOVE SLICE`, then `Enter` builds the
  group + GRID and jumps into the GRID editor; `Esc` returns to setup with the
  raw recording kept as an instrument.
- **From the selected recording or sample (`S`):** select any audio sample or
  recording first (Sample editor or F3 layer list), then click **SLICE SAMPLE
  -> GRID** (or press `S`). The card shows the selected sample (for example
  `I01 'Recording'`) or dims with guidance when none is selected. The Slice
  planner opens over setup defaulting to Instrument Group + GRID and the
  target start channel; `Esc` returns to setup, `Enter` lands in the new GRID.
- **From an instrument group:** click a group under **INSTRUMENT GROUPS** (the
  demo starts with `DRUMS`, `SYNTH`, `ACCENTS`; sliced recordings appear as
  `Recording SLC` groups). Each button has a `+` prefix and the hint above says
  `click a group -> new GRID`. The whole group becomes **one GRID
  instrument/unit** (shown as a single selectable GRID tab), with its member
  instruments mapped to columns one-to-one over consecutive channels. The
  lowest instrument slot becomes the **leftmost** column (e.g. Kick), the
  highest the **rightmost** column. A matching collapsible Pattern channel
  group is added when the span does not overlap an existing group; existing
  channel groups are never trimmed or rewritten. More than 18 groups overflow
  with a `+N more groups - ungroup some on F3` note.
- **From a built-in kit:** click **BOOM**, **PUNCH**, **LO-FI**, **ELECTRO** or
  **CRUNCH** under **DRUM KITS**. GRID renders ten procedural instruments
  into free slots, adds a matching sidebar instrument group and one GRID
  instrument. Every voice gets its own column/channel (hats and toms are
  independent — no shared-lane choke restriction). Kick is the leftmost column,
  Cymbal the rightmost. These five kits and their drum synthesis are adapted
  from **ShAIwhisperer's LoomTrak fork (MIT)**, with thanks.
- **From a ChipTune/SID kit:** click a row under **SID KITS** to
  create a curated kit of live Sound Lab SID instruments in a sidebar
  **Instrument Group** and a GRID: **CHIP CLASSIC** (SID Bass, SID Lead, SID
  Arp, SID Snare, SID Hi-Hat), **CHIP DANCE** (Sub Bass, Sync Lead, Arp, Pad,
  Snare, Noise Perc), **CHIP MELODIC** (Pulse Bass, Pluck, Lead, Bell, Pad,
  Chip Hit), or **C64 3-VOICE** (Pulse Bass, Lead, Chip Drum). Every column
  keeps its live SID patch so it can be edited in Sound Lab later, and gets a
  sensible root note (bass C-3, lead/pad C-4, arp/bell/drums C-5; the GRID
  inherits the song's scale or defaults to C MINOR with scale lock ON). One
  undo removes the whole kit (instruments, group, GRID, scale change).
- **Custom SID kit (`C` / CUSTOM [C]):** opens a two-column picker of all
  24 SID presets. Click a row or press `Space` to mark/unmark and audition it;
  `Up`/`Down` (or wheel) selects and previews, `Left`/`Right` jump columns,
  `Home`/`End` jump; `C` clears
  marks and `D` restores the default CHIP CLASSIC five. Mark 2–16 presets and
  press `Enter` (or **BUILD N COLUMNS [Enter]**) to create a live-SID Group +
  GRID named `SID KIT`; `Esc` cancels. Root notes are assigned automatically
  from each preset's role and the same scale default applies.
- **From the **LOOM3 ACID** preset panel:** the setup screen gives LOOM3 a
  wide, orange-accented panel showing all ten built-in presets as clickable
  cards with their character (`Classic`, `Deep Sub`, `Square`, `Scream`,
  `Hard Acid`, `Liquid`, `Sub Drive`, `Slow Sweep`, `Rubber Glide`, `Bright
  Pluck`). Clicking a card creates a fresh instrument from that preset's
  patch (`C-3`, C Minor) and attaches a 1-channel GRID named after it (e.g.
  `LOOM3 SCREAM`) that opens straight into the horizontal **16-step
  `LOOM3 ACID` sequencer** (playback still runs top-to-bottom across the same
  16 pattern rows). **ACID SEQUENCER [A]** (or `A`) creates the default
  **Loom3 Classic** GRID (`LOOM3`), while **ALL PRESETS [L]** (or `L`) opens
  the full built-in + custom LOOM3 preset picker to create a GRID from any
  saved user preset too. The sequencer
  includes 6 inline live rotary knobs (`CUTOFF`, `RESON.`, `ENV MOD`, `DECAY`,
  `ACCENT`, `DRIVE` — smoothed live even across tied notes), a **`< preset name
  (i/N) >`** selector (the `<`/`>` arrows cycle built-in and custom LOOM3 presets
  immediately; clicking the preset name or pressing `I` opens the scrollable
  preset list starting on the current preset — click/Enter applies as a single
  undo step), `NOTE` / `OCT` /
  `GATE` (`HIT`/`TIE`/`OFF`) / `ACC` / `SLD` / `CUT`-`RES` (`Zxx`/`Yxx`) bar
  lanes, plus `RAND`, `MUT`, `< >` rotate, `-1`/`+1` semitone and `-O`/`+O`
  octave transpose, `CLR`, and **`PLAY L3` / `STOP L3`** right before `PLAY PAT`.
  Piano keys (`Z`–`M` / `Q`–`U`) write the selected step's note and **play it
  live through the current Loom3 patch** (hold to sustain, release to stop;
  `Up`/`Down` pitch changes give a short preview blip). Press **`K`** for
  **KEY JAM** to play and audition melodies through the Loom3 voice without
  editing any steps (press `K` again to return to write + play); `[`/`]`
  change the keyboard octave.
  to loop just that page (vertical `GRID` views have **`PLAY` / `STOP`** in the
  same spot). Click **`STEP`/`ACID`** in the header to toggle between the
  horizontal and vertical views. In **`STEP`** view a single-column Loom3 GRID
  becomes a four-column multi-page overview: `PAGE 1`–`PAGE 4` are drawn side
  by side (all 64 pattern rows at once), the active page has a yellow header and
  cursor border, and playback highlights move from column to column. Click or
  drag-paint any page column to edit that page; clicking a page header selects
  it and previews just that page (switching an active all-pages preview to that
  page alone), plain `Up`/`Down` arrows flow across page boundaries,
  `Left`/`Right` switch pages, and Shift-selection stays on its page
  (copy/paste can target another page by clicking there). `PLAY`/`Space` in this
  view previews all pages one after another instead of looping only one page. Clicking the current
  GRID name in the header
  (`GRID: ...` in vertical view or `LOOM3 ACID: ...` in ACID view) opens a
  scrollable list of existing GRID instruments; click a row or press Enter to
  switch, Esc cancels.
- **Pattern view badges & standalone channels:** multi-column GRIDs add a
  collapsible Pattern-view channel group (expanded groups show a spanning group
  banner; collapsed ones a single header lane), while single-channel GRIDs
  (such as **LOOM3 ACID**) stay as plain standalone channels with no group
  column. **Every** GRID instrument displays clickable **`L3`** (orange) or
  **`GR`** (cyan) badges on Pattern channel headers and on the group
  banner/header to jump directly to `F4 GRID`.
- **On vertical `GRID` Loom3 columns:** unaccented steps write volume `0x40`
  (and velocity level `7` caps at `0x47`, safely below Loom3's `0x48` accent
  threshold), **`Shift+A`** / **`Shift+S`** (or the `ACC` / `SLD` info-strip
  pills) toggle accent and slide, and lit cells display crisp `A`/`S` badges
  (or orange left / cyan bottom edge bars when an FX badge is present).
- **Adding more GRID instruments:** press **`+ GRID`** in the editor header (or
  `Action::GridSetupOpen`) to reopen the setup chooser; **BACK TO GRID**/`Esc`
  closes it. The redesigned setup shows **EXISTING GRIDS** as clickable cards
  at the top, then **TARGET CHANNELS**, the **START FROM AUDIO** cards, groups,
  the wide **LOOM3 ACID** preset panel (ten preset cards plus **ACID
  SEQUENCER [A]** and **ALL PRESETS [L]**), beside the **DRUM KITS** and
  **SID KITS** columns (with **CUSTOM [C]**), and a short flow reminder when
  space allows. Each newly created recording/sample/group/LOOM3 preset/SID
  kit/custom SID kit/drum kit becomes its own active GRID instrument. Spans
  must not overlap; creation is undoable as one module snapshot. Default/SID
  kits also need free consecutive instrument slots.

### Editing the grid

| Control | Action |
|---|---|
| **GRID CHANNELS** `<` / `>` / **AUTO** (setup) | Choose the target start channel (`Left`/`Right`, `Home` resets AUTO); existing notes/events are kept |
| **`<` / `>` / `Tab` / `Shift+Tab`** (editor header) | Switch the active GRID instrument in channel order (instrument groups/kits are single units) |
| Right-click on GRID | Open the floating **SOUND PALETTE** popup near the pointer for the active GRID's column instruments plus **OFF key-off** (right-click again, `Esc`, or clicking outside closes it) |
| Hover a palette swatch | Audition that instrument at its column root note and highlight the swatch; hovering **OFF key-off** auditions nothing |
| Click a palette swatch | Select that instrument as the paint color and close the popup; the grid info strip shows `PAINT` + color chip |
| Click **OFF key-off** (palette) | Select key-off painting and close the popup (`NOTE OFF <scale>` in the info strip); click/drag cells to write `OFF` and stop sustained SID/pad notes. Choosing any sound afterwards clears OFF mode |
| **NOTE** button (shows current pitch + scale) | Open the floating note & scale picker: `ROOT`/`SCALE` controls (click the SCALE value `v` for a dropdown of all scales; steppers still work), `OCT` two-octave pager, `AUTO` follow-column-root, and note tiles |
| Hover a note tile | Audition the active paint sound at that pitch; click a tile to set the pencil pitch and close the picker (`AUTO` clears it) |
| **OFF** (note picker) | Pick key-off as the pencil pitch; painting writes an `OFF` cell that stops a sustained note (FX preserved) |
| **FX** button / `Shift+Enter` | Open FX Assist for the selected GRID cell (effect-only cells included); changes auto-audition the draft effect, `TEST`/`Space` toggles a continuous preview, `AUTO`/`A` toggles auto-preview; Apply Next advances step-by-step and cells show `FX` codes |
| Click a step cell | With the selected paint color/pitch: off cell paints; lit cell of another color/pitch repaints it (keeping velocity/effect); lit cell already matching selects/keeps it so you can edit the cell without deleting it |
| Double-click a step cell | Clear the cell completely (note + FX; one undo step) |
| `Enter` | Toggle paint/clear on the cursor step |
| `Space` | Play/pause the GRID page preview in place (`F5` also starts it) |
| Drag across step cells | Paint a stroke with the selected color (adds/repaints cells; one undo step for the whole stroke) |
| Piano keys (`Z S X D C V ...` / `Q 2 W 3 E ...`) | Write a real note into the cursor step (turns it on; keeps an existing cell's instrument/velocity, new cells use the selected paint color) and immediately audition it through the active sound — in a Loom3 GRID you hear the live acid voice at the snapped pitch while the key is held (release stops it). **`K`** toggles **KEY JAM** (preview-only): piano keys audition notes through the active sound without changing any step |
| `K` (GRID editor) | Toggle **KEY JAM** — piano keys preview the active sound only (no step edits); press again for write + play. Works in both `ACID` and `STEP` views; the footer shows the active mode |
| `[` / `]` | Octave down/up for piano note entry, KEY JAM previews and the ROOT latch |
| `-` / `=` | Lower/raise velocity level 1..8 of the cursor step, or every lit step in the selection |
| **ROOT** button | Latch the selected column's default/root note; press a piano key to set it (`Esc` cancels) |
| **`V8` stepper** (`-` / `+` next to PAINT) | Context velocity stepper: on a cursor step with a note (or a selection containing lit steps) `-`/`+` change that step/selection's velocity and the label shows its level; on an empty step they set the paint velocity (default 8) written into newly placed steps. `Ctrl+Wheel` over a cell nudges the cursor/selection velocity too |
| `Ctrl+E` | Open the generator dialog (EUCLIDEAN or RANDOM fill) for the selection or current column × page |
| `Ctrl+Up` / `Ctrl+Down` | Rotate the target block up/earlier or down/later by one step |
| `F` | Flip the target block vertically (reverse time) |
| `O` | Invert on/off steps in the target block |
| `Ctrl+Left` / `Ctrl+Right` | Mirror the target block's column order left/right |
| `Ctrl+D` | Duplicate the target block to the next 16-step page and select it |
| `Shift`+drag / `Shift`+arrows | Select a rectangular GRID beat block (blue/cyan highlight) within the active GRID instrument |
| `Ctrl+C` / `Ctrl+X` / `Ctrl+V` | Copy / cut / paste the selected GRID block (`Ctrl+V` pastes at the cursor) |
| Left click after copying | Paste the copied block anchored at the clicked cell (notes, instruments/colors and velocities travel; the selection moves to the pasted block, so clicks stamp it again until `Esc`) |
| `Esc` | Clear the GRID selection (stays on GRID; `Esc` again returns to Pattern); closes setup when open |
| Column header (`CHxx-II`) / **PICK** / `I` | Open the instrument picker for that column (click a slot or press Enter; Esc cancels) |
| **`+ COL`** / `Insert` | Extend the GRID by one column/channel on the right; the new column uses the active palette paint color (falling back to the selected instrument), existing channel data is kept, and stale selection/clipboard/drag state is cleared |
| **`- LAST`** | Detach the **last** (rightmost) column from the GRID; the channel and its data stay (removing the final column removes the GRID instrument) |
| **`Delete`** / **`Backspace`** | Clear the selected GRID beat block, or the cursor step when nothing is selected (notes, velocity and FX; undoable) |
| **`Ctrl+Delete`** | Remove (detach) the **currently selected** GRID column |
| **`Ctrl+Shift+Left/Right`** | Reorder the selected GRID column left or right |
| **`< PAGE`** / **`PAGE >`** / `PgUp`/`PgDn` | Previous / next 16-row bar page (wheel over the grid also pages) |
| **`NEW PAT`** | Create a new empty pattern + order and switch GRID to it |
| Arrows | Move the row/column cursor; Left/Right at a GRID edge cross to the adjacent GRID instrument in channel order |
| Horizontal scroll / `Shift`+wheel | Scroll columns when the active grid has more than ten columns |
| **Space / F5 / top-bar PLAY** | Play/pause only the current GRID page in a loop with only the active GRID instrument's channels audible |
| **F6 / top-bar PTN / `PLAY PAT`** | Loop the full current pattern with all channels (GRID together with the rest of the pattern) |
| **F7** | Play the song from the cursor's order/row |
| **F8 / top-bar STOP** | End the GRID preview |

- **Grid-only preview:** pressing PLAY/F5/Space while on the GRID screen does not play
  the song or the whole pattern. It loops the **current 16-step page** and
  filters audio so only the channels of the **active GRID instrument** sound;
  other channels, song order progression and other instruments stay silent. The
  playing step is highlighted in cyan. Press STOP/F8 to end it, leave the GRID
  screen, or start normal playback from another screen (which clears the filter). Editing steps while
  the preview loops changes what you hear on the next pass. To hear GRID
  together with the whole pattern, press **F6** / top-bar **PTN** / the GRID
  **`PLAY PAT`** button instead: that loops the full pattern with every channel
  audible and no row filter.
- **Sound palette & painting:** right-click on the GRID editor to pop up the
  floating **SOUND PALETTE** near the pointer (the sidebar stays on the normal
  instrument list). It lists the distinct instruments bound to the GRID's
  columns (so a kit's ten voices or a group's members) as colored swatches with
  slot number + name. If the GRID was created from an instrument group, the
  palette also follows that group's current membership, so newly added group
  instruments become selectable paint colors without changing GRID columns.
  The popup also includes an **OFF key-off** tile (red swatch): hovering it
  previews nothing; clicking it turns painting into key-off writing so GRID
  steps can stop sustained SID/pad notes. **Hover** a sound swatch to audition
  that instrument at its column root note; it highlights and the status line
  shows `GRID palette: preview ...`. **Click** a swatch to choose that paint
  color (clearing any OFF paint mode) and close the popup; the grid info strip
  shows `PAINT <slot> <name>` + color chip.
  Right-click again, `Esc`, or clicking outside the popup closes it without
  selecting (the outside click is consumed so it does not paint a cell). The
  popup opens next to the click point, clamped to stay over the grid workspace.
  Clicking a cell paints the selected color/pitch into that channel's ordinary
  pattern cell: empty cells turn on, cells of a different color/pitch are
  repainted (keeping velocity and effect), and cells already matching the
  selected color/pitch stay in place so they can be edited (FX, note, velocity)
  without deleting them. **Double-click** a cell to clear it; dragging paints a
  stroke across cells (never clearing cells mid-stroke) and undoes as one step. Each lit cell
  bar/border and column-header tint uses the instrument's derived color, so
  different sounds read like different paint colors even in the same column.
  Palette membership follows the column default instruments; change a column's
  home sound with **PICK** and the palette updates (the picker still remaps hits
  that used the old default on that channel). Painted instruments are ordinary
  pattern-cell instrument numbers, so playback and XM/MOD export need no
  special handling.
- **Note & scale picker:** the **NOTE** button (showing current pitch + scale,
  e.g. `NOTE C-4 MIN`) opens a visual popup with `ROOT` (`C..B`), `SCALE`
  (Chromatic, Minor, Major, Dorian, Penta Min/Maj — click the SCALE value `v`
  to open a dropdown list, or use the `<`/`>` steppers), `OCT` (two octaves)
  and `AUTO`. Hover a note tile to audition the active paint sound at that pitch;
  click it to set the pencil pitch (yellow outline) and close the picker.
  `AUTO` clears the explicit pitch so new cells follow the selected column root
  (cyan outline). When a non-chromatic scale is active, only scale notes are
  offered and piano keys snap to the scale; clicked cells with the same
  sound but a different selected pitch repaint the pitch while keeping
  velocity/FX, and clicking an exact sound+pitch match selects/keeps the cell
  (double-click clears it). The picker's **OFF** button sets key-off as the
  pencil pitch: painted OFF cells show a red `OFF` label, clear instrument and
  volume, preserve FX, and are converted back to real notes when a sound/note
  is painted over them. Key root and scale persist per GRID in `.loomtrak`
  projects.
- **FX Assist in GRID:** click **FX** or press `Shift+Enter` to open the FX
  Assist modal for the selected GRID cell (pattern row = page × 16 + step,
  channel = column). All 40 effects (including SID Y/Z), parameter controls, presets, Apply /
  Apply Next / Clear / Cancel work as in Pattern view; Apply Next advances to
  the next GRID step/page and keeps the modal open.
- **FX audition preview:** while FX Assist is open, effect/parameter changes
  audition the draft cell non-destructively (nothing is written until Apply):
  a one-row loop plays only the target channel with the draft effect applied.
  **AUTO** (default on, `A` toggles, session-remembered) starts/extends a short
  ~1.3 s preview after each change and updates the running loop live; **TEST**
  / `Space` toggles a continuous preview loop; closing, Apply, Apply Next, Clear
  or `Esc` stops it. Empty/effect-only cells synthesize an audible preview note
  from the GRID column root + default sound (Pattern: C-4 + selected
  instrument). Cells with an effect show a
  compact 3-character code badge (`A0F`, etc.) on lit and effect-only cells, and
  the selected-cell info strip shows `STEP <note> FX <code> <name>`. FX codes
  are preserved by painting and travel with copy/cut/paste, rotate, flip,
  mirror and duplicate.
- **Existing pattern data is visible:** any real note in a GRID channel cell
  shows as a lit step, regardless of which instrument wrote it (its color comes
  from the cell's instrument slot). Velocity and piano-note edits preserve the
  cell's existing instrument; a newly lit/painted cell writes the selected paint
  color (or the column's default instrument via `Space` when no palette color is
  chosen), `ROOT` supplies the note. Notes written in the Pattern editor
  therefore appear in GRID automatically.
- **Beat copy/paste:** hold `Shift` and drag across step cells to select a
  block of columns and steps (no steps toggle while selecting; `Shift`+arrows
  extends from the cursor too). `Ctrl+C` copies the block's on/off steps with
  their notes, instruments/colors and velocity levels, and `Ctrl+X` cuts it
  (clearing the selected hits in one undo step). After copying, a plain **left
  click** on another cell pastes the block anchored there: on steps write the
  copied note/instrument/velocity/effect (colors and FX travel with the beat); off steps clear
  note cells inside the block. The selection follows the pasted block, so
  clicking other cells stamps the beat again; `Esc` clears the selection (the
  clipboard remains for `Ctrl+V`). Pasting clips at the current 16-step page and
  active grid's last column, and is a single undoable pattern edit.
- **Velocity / accents:** every hit has a velocity level 1–8, stored as an
  ordinary XM volume-column set-volume byte (`08`, `10`, ..., `40`; full level
  8 is implicit so default hits add no volume column). Level 1 draws a short
  bar and level 8 fills the cell; level 6–7 make good accents. New hits are
  painted at the **paint velocity** shown by the `V8` stepper when the cursor
  is on an empty step (default 8; `-`/`+` change it). Move the cursor onto a
  lit step (or select a block) and the same `-`/`+` buttons — like `-`/`=` or
  **`Ctrl+Wheel`** — change that step/selection's velocity; the label then
  shows the note's level and the info strip shows `STEP C-4 VEL 6/8`.
  Velocity plays, renders to WAV and exports to XM; MOD export converts
  set-volume to `Cxx` as usual.
- **Notes & root notes:** the column header/info strip shows `ROOT C-4` by
  default (clicks and generators write that note). Press a piano key on a step
  to write an absolute note (current octave, `[`/`]` to change); pitched cells
  show their note name over the bar. Click **ROOT** for the selected column and
  press a piano key to set its default/root note — existing hits keep their own
  notes, while new clicks and generators use the root. Root notes are stored in
  the `.loomtrak` `GRID`/`GRDS` chunk and are ignored by XM/MOD export (the
  resulting notes export normally).
- **Rhythm tools:** operations target the selected block if there is one, or
  the current column across the current page otherwise (except horizontal
  mirror, which needs at least two selected columns). `Ctrl+Up`/`Ctrl+Down`
  rotate steps cyclically in time; `F` flips the time order; `O` inverts on/off;
  `Ctrl+Left`/`Ctrl+Right` mirror columns; `Ctrl+D` copies the block to the
  next page, switches there and selects the copy. Each operation is a single
  undoable edit and writes ordinary pattern cells (new hits use the column root
  note at full velocity with the column's default instrument). Each hit keeps
  its instrument/color through rotate, flip, mirror, duplicate and paste;
  invert-created hits use the column default instrument. Because GRID views
  channels, transforms act on all real notes in the target channel cells.
- **Generator dialog (`Ctrl+E`):** opens for the selected block or current
  column × page. `Up`/`Down` or `Tab` chooses a field, `Left`/`Right` (or the
  modal `-`/`+` buttons) adjusts it, `Enter` applies and `Esc` cancels. MODE
  switches between **EUCLIDEAN** (PULSES, CYCLE STEPS, ROTATE; rhythm tiles
  across the target steps per column) and **RANDOM FILL** (DENSITY 1/8–8/8 per
  step, independently per column). The dialog header shows the target columns
  and steps; applying is one undo step.
- **Layout & headers:** the step gutter lists ordinary pattern row numbers
  (`00`–`0F` per page) top-to-bottom with beat bands every four rows; each
  column header shows `CHxx-II` (channel and default instrument slot), and the
  strip below the controls names the selected column's channel, instrument and
  root note. The playing row is highlighted in cyan. The editor title shows the
  active GRID instrument (`GRID: NAME (i/N)`) with `<`/`>`/`Tab` switching and
  a `+ GRID` setup button.
- **Columns extend/detach without deleting data:** `+ COL` maps the next
  channel after the grid span: an existing channel is attached non-destructively
  (its notes stay), or a new empty trailing channel is added when the span runs
  past the module's channel count. `- LAST` only detaches the last column from
  the GRID definition; the channel and its notes remain in the pattern, and
  removing the final column removes the GRID instrument itself. Appending fails
  if the next channel belongs to another GRID instrument.
- **Pattern channel group:** when a GRID instrument attaches to a span with no
  overlapping channel group, it adds a collapsible channel group named after
  the source group/kit (kept in sync as columns extend/detach and removed when
  the GRID instrument is deleted). Collapsing it in Pattern hides the lanes
  visually but does not silence GRID playback; existing channel groups are
  never trimmed/replaced, so overlapping spans simply keep their existing
  grouping.
- **Independent column instruments:** changing a column's default instrument
  remaps existing hits on that channel that used the old default; notes from
  other instruments are preserved. The sidebar instrument group is not mutated.
- **Horizontal scrolling:** ten columns fit on screen at once. Grids with more
  columns show a `COLS a-b/n` indicator; scroll with a horizontal wheel/trackpad
  gesture, `Shift`+wheel, or simply move the selection with Left/Right — the
  view follows the selected column automatically. Left/Right at the first/last
  column crosses to the previous/next GRID instrument in channel order; `Tab`
  and `Shift+Tab` cycle GRID instruments too.
- **Pages:** 16 steps map to 16 consecutive pattern rows (`page * 16 + step`).
  A 64-row pattern has four pages; steps beyond a shorter pattern are disabled.
- **Persistence:** `.loomtrak` stores one GRID instrument in the trailing `GRID`
  chunk (legacy-compatible) or multiple GRID instruments in a trailing `GRDS`
  list chunk with per-column root notes and optional per-GRID key/scale bytes,
  alongside `GRPS`/`IGRP`; older projects without root notes or scale bytes load
  with `C-4` roots and C Chromatic. XM/MOD export keeps the resulting channels,
  notes and velocity bytes and ignores the GRID view binding. Changing the
  module channel count below a GRID span clamps or drops invalid spans
  (overlapping devices are dropped on sanitize).

---

## 7. Orders, song settings and the Song Arranger (`F12` / `ARRANGER`)

### Orders & song settings (`F12`)

- Left list of orders: click/Up/Down/PgUp/PgDn/Home/End selects. `Insert` adds
  an order copying the current one; `Delete` removes it; `Ctrl+Up/Down` moves
  it. `Left`/`Right` assigns the previous/next pattern to the selected order.
  While playing, **double-click an order** (here or in the deck ORDER list) to
  jump playback to it immediately: Song starts that order at row 0, Pattern
  loop switches to that order's pattern, and Jam launches the slot.
- The deck **ORDER** panel footer duplicates the common order actions: `+`
  adds a copy after the selected order, `-` removes the selected order, `N`
  creates a new empty pattern and inserts an order for it (opening it in the
  Pattern editor outside GRID), and `P-`/`P+` assign the previous/next pattern
  to the selected order.
- Song Settings: `Name` + **Rename Module**, `Channels`, `Speed`, `BPM`,
  `Restart order`, `Engine` toggle, action rows (`Arranger`, `New Pat`, `Info`,
  `MIDI`, `ANALYZE`, `ROUTE`; then `Exp MOD`, `Exp WAV`, `Pat WAV` plus
  selected-order info), `Order pattern` and `Pattern rows` steppers, and
  transport buttons. **`MIDI`** opens the Export MIDI scope dialog (below);
  **`ANALYZE`** (or `Ctrl+Shift+A`) opens the read-only Mix Analysis report;
  **`ROUTE`** opens the Routing & Automation modal (below). For a single
  pattern instead of the whole song as WAV, use the top-bar **`PAT WAV`**
  button (or `Ctrl+Shift+W`).

#### Export MIDI (Song, Pattern or Selection)

![Export MIDI scope dialog](../assets/screenshots/midi-export.png)

Click **`MIDI`** on Orders (or run with `--dialog midi`) to open **EXPORT MIDI**:

- Choose **`SONG`** (full order list, arranger lane overrides flattened like
  XM/MOD export), **`PATTERN`** (the current Pattern-window target from row 0)
  or **`SELECTION`** (the current Pattern block selection, compacted to start
  at row 0; only selected channels become tracks). Use `S`/`P`/`L` or
  `Left`/`Right` to switch.
- **`CURRENT CHANNEL ONLY`** (`C`) restricts Song/Pattern scopes to the
  Pattern cursor channel; Selection scope uses its block channels instead.
- Press `Enter` to choose a `.mid` destination in the file browser (defaults:
  `<song>.mid`, `<song>_Pxx.mid`, `<song>_SEL.mid`). The status bar reports
  scope, tracks, notes and duration; `Esc` cancels.

The output is deterministic **SMF type 1, 96 PPQ**: one track per active
channel (up to 16) plus a conductor track with tempo, 4/4 time signature and an
order marker per slot; rows map to `speed * 4` MIDI ticks; `EDx` delays,
volume-column CC7, `8xx` pan→CC10 and a starting Program Change
(`instrument - 1`) are included. Tempo changes, jumps/breaks and other tracker
FX are not baked.

#### Mix Analysis report (`ANALYZE` / `Ctrl+Shift+A`)

![Mix Analysis report](../assets/screenshots/mix-analysis.png)

The **MIX ANALYSIS** dialog measures the song offline through the real engine
using the current mixer and limiter snapshot; it is read-only and never edits
the song or undo history. Pick a tab with `Left`/`Right`, `Tab`, `1`–`6` or a
click:

- **MIX** — loudness (LUFS integrated/momentary/short-term max), true peak,
  RMS/crest, stereo correlation/width, DC, limiter/clipping summary, 10-band
  spectrum and `FEEDBACK` warnings with concrete suggestions.
- **SPECTRUM** — 10 mix bands, 30 third-octave bands, top peaks, centroid,
  rolloff and flatness.
- **MASKING** — isolated pre-master channel stems and pairwise spectral
  overlap/conflict/level-gap pairs (useful to decide what to pan or thin out).
- **CLIPPING** — heard output clip events and limiter hits plus a limiter-bypass
  pass showing raw overload frames and clip events.
- **STEMS** — master vs direct pre-master vs sum of channel stems, with a
  linearity check, Master FX/limiter delta and per-stem energy shares.
- **ARRANGE** — per-order rows/timing/energy/LUFS/notes/active channels,
  channel coverage, unused patterns and structural feedback.

`R` recomputes the current tab after edits; `Up`/`Down`, `PgUp`/`PgDn`,
`Home`/`End` or the mouse wheel scroll; `Esc` closes. Analysis windows use a
short render window (1.5–15 s depending on tab) and mark truncated reports.

#### Routing, send buses, ducking, automation & macros (`ROUTE`)

![Routing modal: per-channel sends, filter and sidechain ducking](../assets/screenshots/routing.png)

Click **`ROUTE`** on Orders (or run with `--dialog route`, `buses`, `automation`
or `macros`) to open the **ROUTING & AUTOMATION** modal. All four tabs edit the
live engine immediately, are undoable, and persist in `.loomtrak` projects
(`MIXR` chunk):

- **CHANNELS (1):** per-channel **SEND A** (Delay bus) and **SEND B** (Reverb
  bus) 0–100%, a per-channel low-pass **FILTER** cutoff (`OPEN` = bypass), and
  **DUCK** sidechain settings. `DUCK SOURCE` picks another channel; when that
  source channel receives a note-on, this channel drops to `1 − DEPTH%` and
  recovers exponentially over `RELEASE` ms. The six fields are rotary knobs
  (same style as GRID): drag a knob vertically or use the mouse wheel over it.
  `Up`/`Down` select a knob, `Left`/`Right` adjust (`Shift` = larger step),
  `PgUp`/`PgDn` change channel; channel rows are clickable too. The left overview shows
  12 channels at a time with compact `CH / SND-A / SND-B / FLT / DUCK` columns;
  beyond 12 channels a vertical scrollbar appears (click/drag the thumb or
  wheel over the list; `PgUp`/`PgDn` keep the selection in view).
- **BUSES (2):** two shared wet-only send buses. Channels tap post-fader into
  the **Delay** bus (BUS A: enable, SYNC/FREE, division `1/16`..`1/2` or free
  ms, feedback, tone, return level) and **Reverb** bus (BUS B: enable, size,
  damp, pre-delay, return level). Returns join the master before Master FX and
  the limiter. `B` switches bus; `Up`/`Down` + `Left`/`Right` adjust.
- **AUTOMATION (3):** song-timeline envelopes for **Volume** (gain multiplier),
  **Pan** (overrides channel pan), **Filter** (sweeps the channel low-pass)
  and **PWM** (overrides SID pulse width on SID channels). Each lane targets
  one channel and holds sorted `(row, value 0–100%)` points over **absolute
  song rows** (order primary pattern rows summed; the editor shows the row
  under the Pattern cursor as `ADD ROW`, and while playing it follows the
  playhead). Between points values interpolate linearly; before the first /
  after the last point they hold. `N` adds a lane, `Ins`/`A` adds a point at
  the edit row, `Del`/`Backspace` removes the selected point, `X` deletes the
  lane; `Up`/`Down` pick `CHANNEL`/`PARAMETER`/`POINT`/`ROW`/`VALUE`,
  `Left`/`Right` adjust (`Shift` = coarse), `PgUp`/`PgDn` switch lanes.
- **MACROS (4):** eight macros, each with a value 0–100% and a target kind
  (`NONE`, `MASTER FX`, `SEND A`, `SEND B`, `CH FILTER`, `BUS RETURN`,
  `DUCK DEPTH`) plus target index. Turning the value writes the target
  absolutely (percent mapped onto that target's range) and changing the kind
  or target applies the stored value immediately. `Up`/`Down` select a macro,
  `Left`/`Right` change the value (`Shift` = faster), `T`/`Shift+T` cycle the
  target kind, `[`/`]` change the target index, `L` arms MIDI learn for the
  selected macro and `U` clears its mappings.

**MIDI learn:** in the **Master FX Rack**, `Left`/`Right` (or click / scroll)
select one of the 12 knobs, `L` arms **MIDI learn** (`SEL … MIDI: unbound`),
and the next incoming CC binds it (`MIDI: CH1 CC74`). `U` clears the selected
knob's mapping. Learning only binds — the learning CC itself does not move the
knob — and learned CCs drive the knob or macro afterwards even with the dialog
closed (learned Launchkey CCs take priority over the default Launchkey knob
actions). Mappings are saved in the same `MIXR` chunk.

### Song Arranger (`ARRANGER` tab or `Ctrl+Shift+M`)

The Arranger is a grid of **song slots** (rows, one per order) × **channels**
(8 columns at a time with the horizontal channel bar). Each cell is a channel
lane:

- **`P00`** — **Primary**: plays that channel from the slot's primary pattern
  (`orders[slot]`), the pattern still edited in the Pattern screen.
- **`*P03`** — **Pattern override**: borrows this channel column from another
  source pattern.
- **`OFF`** — silences this channel in this slot.

Example: keep drums on Pattern 00 channels 1–2 for the whole song, then swap
only the lead column on channels 3–7 in later slots without duplicating the
drum data.

| Input | Action |
|---|---|
| `Up`/`Down`, `PgUp`/`PgDn`, `Home`/`End` | Select slot |
| `Left`/`Right`, `Tab`/`Shift+Tab` | Move channel cursor |
| `Enter` or click a cell | Open **Lane Source** picker: Primary / OFF / any pattern (with row/event counts) |
| `Delete`/`Backspace` | Reset lane to Primary |
| `O` | Toggle lane OFF / Primary |
| `Insert` | Add slot after selected (copies its lanes) |
| `Ctrl+Delete` | Remove selected slot |
| `Ctrl+Up`/`Ctrl+Down` | Move selected slot |
| `U` or **To Pat** | Materialize resolved slot into a new unique pattern, clear its overrides |
| Mouse wheel | Scroll slots; horizontal wheel/trackpad pages channels |
| Buttons | `+Slot`, `-Slot`, `Up`, `Down`, `Pick`, `To Pat`, `Save Proj`; per-channel header `ROUTE` / `PAN` |

Notes:

- Each channel header shows `CHxx` with `A`/`B`/`F`/`D` flags when Send A,
  Send B, the low-pass filter or ducking is active. **`ROUTE`** opens Routing &
  Automation on that channel’s `CHANNELS` tab; **`PAN`** opens a quick pan
  popup (slider, `L`/`C`/`R` presets, `-`/`+` steps; `Left`/`Right` also step
  and `Esc` closes).
- Pattern screen channel headers show `Pxx`/`OFF` badges for overridden lanes
  in the selected slot. The Pattern editor always edits the slot's primary
  pattern.
- Playback resolves lanes per channel in Song, Play From Cursor, Live Jam and
  WAV/CLI renders. Slot length follows the primary pattern; shorter source
  lanes read as empty rows, longer ones are clipped.
- `To Pat` is the fast "make unique": it combines the primary pattern with the
  slot's effective lanes into a new pattern and assigns it to that slot.
- Slot/lane operations (including To Pat) are undoable with the global
  undo/redo history (`Ctrl+Z` / `Ctrl+Y` or sidebar buttons).

---

## 8. Live Jam (`Ctrl+J` / `JAM`)

- **Color-coded clip grid (`CLIPS`):** 40 clips per page in a 4×10 grid; each
  tile uses its pattern's colour, shows a `*` badge for `ARRANGER` lane
  overrides, an active-channel dot strip, a live progress bar while playing,
  and a `NEXT IN Xr` quantize countdown when queued.
- **Launch Quantize (`Shift+Q`):** cycle `PAT`, `16r` (1 bar), `32r` (2 bars),
  or `NOW` for tight mid-pattern switches.
- **Auto-Chain (`Shift+C`):** toggle `LOOP` (stay on current clip) vs `SEQ`
  (advance sequentially to the next clip).
- **Capture Performance (`CAP`, `Shift+R` / `APPLY`, `Shift+A` / `CLR`):**
  record launched clips into a live sequence, then commit them undoably into
  the song's orders (preserving lane overrides).
- **`STEMS` view (`Tab`):** scene × channel live mute/launch matrix with live
  VU bars, horizontal/vertical scrolling, and `ALL ON` unmute button.
- **Click** a clip: if stopped, plays it now; if Jam is already playing, it is
  queued for the next quantize boundary (`NEXT IN Xr`). **Shift+click** or
  `Shift+Enter` launches immediately. `Ctrl+1–0` queues clips 01–10 on the
  current page (`Ctrl+Shift+1–0` launches now), leaving the full two-octave
  tracker piano keyboard untouched.
- **Scale Lock & Pads:** `LOCK` on/off, `ROOT` cycles C–B, and the scale popup
  picks from 16 built-in scales plus custom song scales. Use piano keys *or* the
  dynamic **`SCALE PADS N`** / **`FREE PADS 12`** strip in the right panel
  (sized to the selected scale's exact note count) to jam notes in key.

---

## 8a. AI Assist, MCP Server, Welcome & Updates

See [AI Assist, MCP Server, Welcome & Updates](AI_AND_MCP.md) for the built-in
**AI** panel (`Ctrl+Shift+I`), the `loomtrak mcp [--live | --file PATH | --new]`
server (84 tools, including `create_starter` song templates, scale/roman harmony helpers (`get_scale`, `write_progression`), deterministic `generate_melody`/`generate_bassline`/`generate_arp`/`generate_chords`/`develop_motif`, `write_track` degree/roman input, `analyze_composition`/`critique_melody` feedback, mixed-layer `add_layer`/`edit_layer`/`remove_layer`/`apply_motion_recipe`/`analyze_timbre`, drum/SID kit `create_sid_kit`/`create_grid_from_sid_presets`/`get_grid`/`generate_drums`, role-tagged `list_presets`, deterministic mix/spectrum/masking/clipping/stem/arrangement analysis, groove/batch/arrangement transforms, routing/send-bus/automation/macro tools and MIDI export), the startup **Welcome** dialog (templates & recovery), and
the SHA-256-verified **`latest.json`** update checker.

---

## 8b. Visualizer (`Ctrl+K` / `VIS`)

The **VIS** tab turns LoomTrak into a light show while it plays:

- **Channel scopes** — one oscilloscope per channel, triggered on rising zero
  crossings so waveforms stand still, with gentle auto-gain for quiet parts.
  Click a scope to mute/unmute that channel; the cursor channel has a brighter
  frame.
- **Spectrum** — 40 LED bars from 30 Hz to 18 kHz with white peak caps that
  hold and fall.
- **Stereo** — a mid/side vectorscope (mono is a vertical line, wide stereo
  spreads sideways) with a correlation meter (`+1` mono, `0` wide, `-1` out of
  phase).

Click the deck's **SCOPE** box on any screen to switch it to a mini spectrum
and back. `Ctrl+K` opens the Visualizer from any editor.

---

## 8c. Colour themes (`Ctrl+Shift+T` / THEME)

LoomTrak includes nine built-in palette presets:

| Preset | `--theme` value | Character |
|---|---|---|
| **Classic VGA** (default) | `classic-vga` | Original LoomTrak VGA look, unchanged |
| **Green Phosphor** | `green-phosphor` | Green CRT-style ramp with warm accents |
| **Amber Phosphor** | `amber-phosphor` | Amber CRT-style ramp with red warnings |
| **Cobalt** | `cobalt` | Bright saturated blue/cyan palette |
| **Royal Blue** | `royal-blue` | Brighter royal-blue palette |
| **Graphite Orange** | `graphite-orange` | Dark slate/grey with orange highlights |
| **Steel Teal** | `steel-teal` | Slate panels with cyan/green accents |
| **Lagoon** | `lagoon` | Teal-blue panels with aqua/green highlights |
| **High Contrast** | `high-contrast` | High-contrast, colorblind-safe accessibility palette |

- Click the top-bar **THEME** button just before **`? F1`** to open a popup
  listing all nine presets: the current one is marked `*`, hover highlights a
  row, click or `Up`/`Down` + `Enter` selects it, and `Esc`/clicking outside
  closes without changing. **`Ctrl+Shift+T`** still cycles presets quickly from
  any screen; the status bar shows the new theme name.
- Interactive selection is **remembered for the next launch** automatically
  (saved on change to a small per-user config file: Linux
  `$XDG_CONFIG_HOME/loomtrak/theme` or `~/.config/loomtrak/theme`, macOS
  `~/Library/Application Support/loomtrak/theme`, Windows
  `%APPDATA%\loomtrak\theme`). Headless `--screenshot` runs ignore the saved
  preset unless `--theme` is given, keeping docs renders deterministic.
- Start with a specific preset for one launch using `--theme NAME` (for
  example `loomtrak --theme amber-phosphor`); cycling afterwards saves the new
  choice as usual.
- **Classic VGA** remains pixel-identical to the default renderer; the other
  presets remap every rendered colour while keeping functional accents (EDIT
  yellow/amber, REC red, limiter/VU colours) distinct.
- These presets are **original palette interpretations** with neutral colour
  names; no logos, fonts, artwork or UI layouts are copied, and LoomTrak is
  independent of any classic hardware or tracker rights holders.

---

## 9. Mixer, engine and Song Info

- The sidebar **MIXER** pages through 10-channel banks with the wheel.
  **M always mutes** and **S always solos** (even if Shift is held).
- **Strip modes (`VOL` / `PAN` / `WID`):** header buttons choose which parameter
  the row number and bar edit. **VOL** is channel volume 0–200% (default 100%);
  **PAN** is channel pan/balance 0–255 (default 128 = centre, centered bar);
  **WID** is stereo width 0–200% (default 100%; 0% folds a stereo sample to
  mono mid, 200% widens the side signal). Click the numeric value to reset the
  active parameter to its default.
- **Stereo mixing:** stereo samples keep their L/R content. The channel's
  effective pan (sample panning + pattern pan effects/envelopes + mixer pan)
  acts as a balance control on stereo samples (centre passes both channels
  through, extremes fade the opposite side), while mono samples keep the
  existing equal-power pan law. Width is applied to stereo samples only as a
  mid/side scale before pan; mono samples ignore width. Mixer pan/width are
  captured in the mixer snapshot for pattern/song WAV exports.
- **Master volume and per-channel faders:** each sidebar mixer row shows the
  active strip value as a number (VOL/WID 000–200, PAN 000–255) and a horizontal
  bar. Click/drag the bar to set the value; click the numeric value to reset
  it. The **MSTR** strip at the bottom of the mixer panel controls master output:
  drag the bar, use the **−**/**+** buttons (5% steps), or click the percentage
  to reset 100%. Default 100% is unity gain (already louder than earlier
  builds, which had a fixed lower master gain); raise it toward 200% to boost
  quiet songs or lower it for headroom. Multi-channel tracker mixes can sum
  above full scale, so LoomTrak runs the final output through a transparent
  lookahead peak limiter (2 ms lookahead, 80 ms release, default 0.98 ceiling):
  material below the ceiling stays linear and over-ceiling peaks are turned
  down smoothly instead of distorting. The fader levels multiply on top of
  XM sample/pattern volume and global volume, so they never rewrite pattern
  data. **Mixer and limiter state is saved per song in `.loomtrak` projects**
  (`MIXS` chunk: master volume, every channel's volume/pan/width, mute/solo,
  limiter ON/OFF and ceiling). Opening or switching songs loads that song's
  stored settings; new songs and files without stored mixer data (XM/MOD/S3M/
  IT/SID and older `.loomtrak` files) start from neutral defaults instead of
  inheriting the previous song's mixer. Mixer changes mark the song modified so
  autosave and the close prompt capture them, and GUI WAV/CLI renders use the
  loaded song's mixer and limiter. Saving as XM warns that `mixer/limiter` (plus
  Master FX, routing/automation and scale data) cannot be stored; use
  `.loomtrak` to keep them. Mixer moves are live controls and are not separate
  `Ctrl+Z` undo steps (undoing a note/routing edit keeps the current live mix).
- **Audio monitor & limiter settings:** the sidebar **AUDIO** strip shows
  smoothed DSP load (engine render time vs. audio buffer, with a bar), the
  stereo peak before the limiter in dBFS, `L` (frames caught by the limiter)
  and `C` (hard-clipped frames when the limiter is off). Peak and counters use
  a slow-release hold and refresh 8×/sec so the readout stays easy on the eyes;
  the peak is green while the limiter protects it, yellow if the limiter is
  bypassed, and red only when hard clips are counted. Click the strip to open
  **Audio Monitor & Limiter**:
  - live meters and advice (green healthy, yellow high DSP load / limiter
    catching peaks / bypassed, red hard clipping);
  - **LIMITER ON/OFF** click or `L` — bypassing hard-clamps at 0 dBFS and
    counts hard clips;
  - ceiling presets **-0.2 / -1 / -3 / -6 dBFS** click or `Left`/`Right`
    (lower ceilings give more headroom before limiting);
  - **MSTR -5%** click or `M` to lower master manually (no hidden auto-gain)
    and **RESET COUNTERS** click or `R`;
  - the limiter ON/OFF state and ceiling are stored per song in `.loomtrak`
    (`MIXS`) and loaded when you switch songs (defaults for files without it);
  - `Esc`/`Enter`/CLOSE returns to the screen. `F1` or the dialog `?` opens
    contextual help.
- **Master FX Rack (`FX` button on the sidebar `MSTR` bar):**

![Master FX Rack: Drive/Crush, Ping-Pong Delay, Stereo Reverb and presets](../assets/screenshots/master-fx.png)

  Opens a retro rotary-knob bus processor that runs right before the lookahead
  limiter so live playback, previews, and offline WAV export sound identical
  (bypassed by default so existing songs remain bit-exact; tails ring out
  naturally on stop):
  - **Drive / Crush (orange):** sample-rate hold (`1–16x`), bit depth (`4–16 b`),
    asymmetric soft saturation (`0–100%`), and post-drive low-pass tone warmth.
  - **Ping-Pong Delay (cyan):** tempo-synced (`1/16`, `1/8D`, `1/8`, `1/4`,
    `3/8`, `1/2`) or free ms (`40–1500 ms`) with click-free smoothing,
    cross-fed L→R→L bounces, tape HF damping, feedback (`0–92%`), and wet mix.
  - **Stereo Reverb (magenta):** Freeverb-inspired 8-comb + 4-allpass stereo
    topology with pre-delay (`0–80 ms`), room size, HF damping, and wet mix.
  - **6 presets:** `OFF`, `TAPE WARM`, `DUB ECHO`, `DARK HALL`, `CRUNCH BUS`,
    and `ACID SPACE`.
  - Drag any knob vertically or scroll the mouse wheel (`Space` plays/pauses
    while tweaking; `Esc` closes). `Left`/`Right` or click/scroll selects a
    knob for **MIDI learn**: press `L` then move any MIDI controller to bind
    it, `U` to clear the selected knob's mapping; all 12 knobs can be mapped
    and learned CCs keep working with the rack closed. Saved losslessly in
    `.loomtrak` (`MFX1` chunk; MIDI mappings in `MIXR`) with full undo/redo.
- **Dual engine:** click the top-bar `XM-LIN` / `PT-AMI` badge, or use
  *Orders → Engine*.
  - **XM-LIN** (FastTracker II linear periods): even 64-unit-per-semitone
    spacing; consistent slide speed across octaves; default for `.xm`.
  - **PT-AMI** (ProTracker/Amiga periods): classic period table; slides feel
    smaller at low notes and larger at high notes; default for `.mod` and
    `.s3m` (`.it` files use their own linear/Amiga slide flag).
  - Only pitch/period math and slide/vibrato scaling change. Timing, effects,
    envelopes, mixer, channels, Jam and pattern flow stay identical. Switch
    while stopped for clean A/B comparison.
- **Song Info (`I`):** name, author/tracker field, format, source path/size,
  folder position, modified state, engine, channels, speed/BPM,
  patterns/orders, instruments/samples, arranger overrides and estimated
  length. Buttons **< PREV** / **NEXT >** browse other songs in the same
  folder; **Rename Name** and **Edit Author** (`N`/`T` shortcuts while open).
  Clicking the carved yellow song title in the top bar opens the **SONG /
  SONGS IN FOLDER** dialog with Open/Import SID/New/Save/Save As/Project/Export
  actions and the folder list (its **INFO** button or `I` opens Song Info). XM
  stores a 20-char module name and 20-char **tracker/author** string;
  LoomTrak's `.loomtrak` projects keep both. MOD has only a 20-char title.
  For imported S3M/IT/SID songs the Format row reads *Scream Tracker 3 S3M*,
  *Impulse Tracker IT* or *Commodore 64 SID/PSID* and, when the conversion
  dropped or approximated anything, a **NOTES (n)** button opens the **IMPORT
  NOTES** dialog with the
  full list (scroll with arrows/PgUp/PgDn/wheel; Esc closes). `loomtrak info
  FILE` prints the same summary in the terminal.

---

## 10. Files, projects, export and WAV progress

- **`F9` Open:** file browser lists `.xm`, `.mod`, `.s3m`, `.it`, `.sid` and
  `.loomtrak`. Enter or click opens; Backspace goes to parent; Tab switches
  list/filename in save dialogs. In any Save XM / Save Project / Export file
  dialog, **Load Song** (or `F9`) switches that same dialog to Open mode so you
  can load a module or project without cancelling first.
- **Song dialog & previous / next song in the folder:** click the song title in
  the top bar to open the **SONG / SONGS IN FOLDER** dialog.

  ![Song / Songs in Folder dialog](../assets/screenshots/song-list.png)

  It works for
  unsaved songs too and provides **OPEN...** (`O`, browse any supported
  module/project), **IMPORT SID...** (`D`, browse and convert a C64 `.sid`
  file), **NEW SONG** (`N`, confirms discarding unsaved edits),
  **SAVE** (`S`, quick-saves to the current path/format or opens Save XM),
  **SAVE AS XM** (`A`), **SAVE PROJECT** (`P`, `.loomtrak`), **EXPORT WAV**
  (`W`), **EXPORT MOD** (`M`) and **PAT WAV** (`T`), alongside the folder list:
  when the song has a saved path click a row (or press `Enter`) to load it —
  unsaved songs still list supported songs from the last folder; `*` marks the
  loaded song; `I` or **INFO** opens Song Info. You can also use `Ctrl+PgUp` /
  `Ctrl+PgDn`, the `<` / `>` buttons just before **PLAY** in the top bar, or
  **< PREV** / **NEXT >** in Song Info to step through every supported
  module/project in the same folder (`.xm`, `.mod`, `.s3m`, `.it`, `.sid`,
  `.loomtrak`).
  Navigation wraps around; Song Info shows
  `song 4 of 12` and the status bar shows the position after loading. Unsaved
  changes are confirmed first. If a song is playing when you step or pick, the
  new song starts playing too in the same mode (Song, Pattern loop or Jam); a
  paused or stopped song stays silent.
- **Opening S3M and IT songs:** Scream Tracker 3 and Impulse Tracker modules
  are converted into LoomTrak's XM engine as they load: notes, instruments,
  samples (including IT 2.14/2.15 compressed ones), envelopes, channel panning
  and effects are translated to their closest XM equivalents. The status bar
  says how many conversion notes were recorded; open **Song Info** (`I`) and
  click **NOTES (n)** to read them in the **IMPORT NOTES** dialog, or run
  `loomtrak info song.it` to list them in the terminal (for example
  "panbrello (Yxy) is not supported and was dropped").
  Adlib FM instruments, IT new-note actions, filters and pitch envelopes are
  not supported. See [S3M and IT import](REFERENCE.md#s3m-and-it-import) for
  the full conversion table and what is approximated.
- **Importing C64 SID files:** use **IMPORT SID...** (`D`) in the song-title
  dialog (or open a `.sid` file with `F9`/`OPEN...`/the CLI). LoomTrak runs
  the PSID 6502 player in a small built-in emulator, captures the three SID
  voice registers at the native 50 Hz PAL / 60 Hz NTSC frame rate, and turns
  them into a 3-channel tracker song with live **CHIPTUNE/SID** layer
  instruments (ordinary F3 layers with editable Sound Lab recipes, so they can
  be revisited, mixed or copied like any other layer) and `Yxx` pulse-width /
  `Zxx` filter-cutoff automation. Exact captured SID frequency, pulse-width,
  ADSR and waveform/control registers are also stored as hidden per-cell
  automation (saved in `.loomtrak` as `SIDA`/`SIDR`), so fractional arpeggios,
  PWM, mid-note timbre changes and drum release cutoffs keep their original
  sound instead of being rounded to notes/percentages.
  The capture follows the tune until its loop is detected (full songs, not
  just the first repeating phrase); very long tunes use taller patterns so
  they fit the tracker's pattern limit, and the first/main subtune selected by
  the PSID header is imported. Generated SID patch instruments are grouped in
  the sidebar under the SID song title. Ring modulation and oscillator sync
  control bits are captured along with the source oscillator's hidden per-row
  frequency every row (`SIDM` chunk, including pre-note automation), played
  per voice through an internal muted modulator oscillator so ring/sync timbre
  and phase stay stable across patterns. Conversion notes report the subtune
  count and approximation limits (shared-filter routing and per-voice
  filter/modulator modelling). `.loomtrak` keeps the imported SID layer recipes (`SNDG`) and
  automation; XM export bakes 16 multisamples per single-SID instrument and
  strips the SID-only effects; MOD export bakes one C-4 sample. RSID files
  that require copyrighted C64 KERNAL/BASIC ROMs are rejected with a clear
  error. See [SID import](REFERENCE.md#sid-psid-import).
- **`F10` Save XM:** standard XM 1.04. If arranger overrides are active they
  are flattened into full patterns and orders (status bar notes this).
- **`Ctrl+Shift+S` Save Project:** native `.loomtrak` file storing XM data plus
  the non-destructive arranger matrix. `Ctrl+S` quick-saves in the format of the
  current path (`.loomtrak` stays native; XM stays XM). Songs opened from
  `.mod`, `.s3m`, `.it` or `.sid` are never overwritten in place: `Ctrl+S` opens
  *Save XM* with `<name>.xm` in the same folder.
- **`Ctrl+M` Export MOD:** 4-channel 31-sample 8-bit MOD with conversion
  warnings. Arranger lanes are flattened first. MOD limits apply (64 rows,
  octave folding, loss of envelopes/panning/unsupported effects).
- **`MIDI` Export MIDI:** Orders `MIDI` opens the Song/Pattern/Selection
  scope dialog and writes an SMF type 1 `.mid` file (see the Orders section).
  It never changes the song or undo history.
- **Mix Analysis:** Orders `ANALYZE` (or `Ctrl+Shift+A`) opens the six-tab
  read-only loudness/spectrum/masking/clipping/stems/arrangement report with
  feedback (see the Orders section).
- **Routing & Automation:** Orders `ROUTE` opens per-channel sends/filter/
  sidechain ducking, shared Delay/Reverb send buses, song-row automation
  envelopes and 8 macros (see the Orders section); Master FX knobs support
  MIDI learn. Stored in `.loomtrak` `MIXR` chunks.
- **`F11` Export WAV:** 44.1 kHz 16-bit stereo render. Render uses the mixer
  state at the moment export starts (master volume, per-channel faders and
  mute/solo), so the file matches what you hear. Runs on a background thread
  with the **EXPORTING WAV** dialog: segmented progress bar, rendered seconds
  vs. estimated length, extended-render mode for looping songs hitting the
  600 s cap, and **CANCEL EXPORT** (`Esc`). Cancel/error leaves an existing
  destination file untouched and removes temporary `.part` files.
- **Import audio:** `Ctrl+I`, the Sample header's `Import...` button, or Add
  Instrument → `IMPORT AUDIO AS NEW INSTRUMENT` opens the audio browser for
  WAV, MP3 and FLAC. Multi-select with Ctrl-click, Shift-click, Space, or
  Ctrl+A: Ctrl+I / Sample import adds all marked files as samples to the
  current instrument; Add Instrument import creates one new instrument per
  file and can optionally group them in the sidebar. WAV supports RIFF/WAVE
  8/16/24/32-bit PCM and float32; MP3 supports MPEG Layer III (ID3 tags
  skipped, LAME gapless trimming); FLAC is decoded with optional leading ID3v2
  skipped. Mono and stereo are supported; stereo files stay interleaved stereo
  samples (kept losslessly in `.loomtrak`; XM/MOD exports downmix to mono).
  There is no internal frame cap: WAV/MP3/FLAC imports decode the full file;
  only XM/MOD exports truncate samples to the legacy 131,070-frame limit.
- **Recording & resampling:** **Record** captures a live audio input into a new instrument or current instrument (remembered input device; **SLICE AFTER** opens the planner right after stopping, default ON; New Layer -> RECORD records directly into the current instrument as a layer); **Render** bounces the current pattern, one channel or the full song to a stereo sample; **Trim** cleans silence in place; **Slice** plans transient, beat-grid, equal or manual cuts with click/Space slice audition and click-select + Delete/REMOVE SLICE removal before applying, and writes a merged sample-map instrument, a GRID-ready instrument group, or replaces the source layer with multiple layers in the same instrument. The Sample editor now has a zoomable waveform workspace (time ruler, loop/selection lanes, wheel/keys zoom+scroll) and tabbed EDIT / LOOP-FX / PARAMS / INFO inspector. All are undoable and embed normally (`STRS` keeps stereo and long PCM in `.loomtrak`; XM/MOD exports downmix/truncate).
- **Stereo sample editing:** the Sample child editor draws stereo samples as
  stacked L (cyan) / R (green) waveform lanes, reports per-channel RMS/DC and
  L/R correlation, and adds whole-sample tools: **Mono** (downmix L+R), **Swap**
  (exchange L/R), **To M/S** (encode L=Mid, R=Side so side/mid can be edited
  independently), **To L/R** (decode back), **Narrow** (side ×0.75) and
  **Widen** (side ×1.25). All are one undoable step; selection edits (crop,
  silence, fades) keep stereo frame pairing.
- **New (`Ctrl+N`):** asks before discarding unsaved changes.
- **Closing the window:** if the song has unsaved changes, a prompt offers
  **SAVE & CLOSE** (`S`/`Enter`; saves in place when the song has a native
  `.xm`/`.loomtrak` path, or opens the Save dialog for untitled/imported
  songs), **DON'T SAVE** (`D`) or **CANCEL** (`Esc`). The app exits after a
  successful save, stays open if saving is cancelled or fails, and restores any
  dialog that was open before Cancel.
- **Overwrite protection:** saving/exporting over an existing file shows a
  confirmation dialog. `loomtrak` itself never overwrites silently.

---

## 11. Command line quick reference

```text
loomtrak [OPTIONS] [FILE.xm|FILE.mod|FILE.s3m|FILE.it|FILE.sid|FILE.loomtrak]
                                                      Open GUI (with module/project)
loomtrak render <FILE> [-o OUT.wav] [--rate HZ] [--duration SECS]
loomtrak info <FILE>                                  Print module metadata (+ S3M/IT/SID import notes)
loomtrak export-mod <FILE> [-o OUT.mod]               Export 4-channel MOD
loomtrak demo [OUT.xm]                                Write built-in demo song
loomtrak help | --help                                Show CLI help
loomtrak version                                      Show version
```

GUI options: `--screenshot FILE.ppm`, `--screen pattern|instrument|sample|orders|arranger|grid|jam|help|tutorial|vis`,
`--dialog open|save|project|export|import|message|confirm|prompt|fxassist|tools|soundlab|lanepicker|info|songlist|audio|record|render|midi|analysis|masterfx|notes|help`,
`--theme NAME`, `--mute-audio`, `--scale 1|2`.

---

## Workflow recipes

### A. Make your first edit in 60 seconds

1. Launch LoomTrak (demo loads), press `F5` to hear it, `F8` to stop.
2. Press `F2` to open Pattern. Ensure status shows **EDIT** (`Ctrl+Space`).
3. Move to an empty row with arrows, press `Z` to write a C-4 note.
4. Press `Enter` on that cell to open FX Assist, pick `4 Vibrato`, click
   **Classic**, press `Enter` to insert.
5. Press `F5`. If you don't like it, `Ctrl+Z` undoes the effect.

### B. Repeat a part and change one channel (Arranger)

1. Press `Ctrl+Shift+M` to open the Arranger. Existing orders show `Pxx` in every
   channel (Primary).
2. Click a cell for another channel in a later slot, choose a source pattern
   (e.g., `P02`) in the Lane Source picker.
3. Click another cell and press `O` to mute that channel for a breakdown.
4. Press `F5` to hear the mixed arrangement.
5. Select the slot and press `U` (**To Pat**) to bake it into a new unique
   pattern for detailed editing in Pattern.
6. Save non-destructively with `Ctrl+Shift+S` (`.loomtrak`), or save XM with
   `F10` (lanes flatten).

### C. Give a pattern a quick variation

1. In Orders (`F12`), select the order you want to vary and press `New` (or
   use Arranger **To Pat**).
2. In Pattern, `Ctrl+E` interpolates volume/effect columns between two rows.
3. Select a block with `Shift+Arrows`, press `Ctrl+Shift+Up/Down` to transpose
   it, or `Ctrl+C`/`Ctrl+V` to repeat it.
4. `Ctrl+Z` reverts any step you dislike.

### D. Program an effect column fast with FX Assist

1. Put the cursor on a row and press `Enter`.
2. Choose `0 Arpeggio`, click **Major** preset, press `Shift+Enter`: the effect
   is inserted and the picker moves to the next row keeping your settings.
3. Repeat `Shift+Enter` down the column, changing presets or sliders as needed.
4. Press `Esc` when done; `Ctrl+Z` steps back through every insert.

### E. Jam a layered arrangement and snap to scale

1. Press `Ctrl+J` (while the song is stopped or playing).
2. Pick a root and scale, enable `LOCK`, and press piano keys to audition
   notes snapped to key.
3. Click a clip to queue it for the next pattern boundary, or Shift+click to
   launch immediately.
4. Use the sidebar Mixer `M`/`S` buttons and volume faders to balance
   channels, and wheel to page banks.

### F. Export while watching progress

1. Press `F11` (or Orders → `Exp WAV`), choose a filename, press Enter.
2. Watch the **EXPORTING WAV** dialog: segmented bar, rendered/estimated
   seconds. For loops past the estimate it switches to extended render.
3. Press `CANCEL EXPORT` (or `Esc`) if needed; an existing output file remains
   untouched and temporary files are cleaned up.
4. To render **only the current pattern once**, use top-bar `PAT WAV` or
   `Ctrl+Shift+W` instead of `F11`; the dialog suggests `<song>_Pxx.wav`.

---

## Keyboard reference (most used)

| Key | Action |
|---|---|
| `F1` | Contextual visual help for current screen/dialog (`Esc`/`F1` closes; `?` button in dialogs) |
| `F2`/`F3`/`F4` | Pattern / Instrument (Layers) / GRID |
| `F5`/`F6`/`F7`/`F8` | Play song / Play pattern / Play from cursor / Stop |
| `P` / `Pause` | Pause/resume playback |
| `F9`/`F10`/`F11` | Open / Save XM / Export WAV |
| `F12` | Orders & song settings |
| `Ctrl+T` | Guided tutorial (LoomTrak Academy) |
| `Ctrl+J` | Live Jam |
| `Ctrl+K` | Visualizer (channel scopes, spectrum, vectorscope) |
| `Ctrl+Shift+T` | Cycle colour theme preset (top-bar THEME button opens a dropdown to pick one) |
| `Ctrl+Shift+M` | Song Arranger |
| `Ctrl+Shift+A` | Mix Analysis report (mix/spectrum/masking/clipping/stems/arrangement) |
| `F4` / `Ctrl+Shift+B` | GRID step sequencer |
| `Ctrl+Shift+S` | Save native `.loomtrak` project |
| `Ctrl+M` | Export ProTracker MOD |
| `Ctrl+I` | Import audio sample (WAV/MP3/FLAC) |
| `Ctrl+O`/`Ctrl+S`/`Ctrl+N` | Open / Quick save / New |
| `Ctrl+Z`/`Ctrl+Y`/`Ctrl+Shift+Z` | Undo / Redo (global edits; Shift+Z redoes; status names the action) |
| `Ctrl+Shift+W` | Export the current pattern to WAV (`PAT WAV`) |
| `Ctrl+Shift+R` | Rescan MIDI inputs (`RESCAN`) |
| `Ctrl+F` | Toggle playback follow |
| `Ctrl+PgUp`/`Ctrl+PgDn` | Previous / next song in the same folder |
| `I` | Song Info |
| `Shift+F8` | Panic / All Notes Off (silences all voices and previews immediately) |
| `Ctrl+Shift+L` | Toggle integer pixel scaling vs. FIT stretching |
| `Ctrl+Shift+U` | Clone / make current pattern unique |
| `Ctrl+Enter` | Jump to the instrument under the cursor (Pattern / GRID) |
| `Ctrl+Delete` / `Ctrl+Shift+Left/Right` | Remove / reorder selected GRID column (on GRID screen) |
| `Esc` | Cancel / stop / back to Pattern |

### Format Comparison Matrix

| Format | Open | Save / Export | What is preserved |
|---|:---:|:---:|---|
| **`.loomtrak` v2** | Yes | Yes (`Ctrl+Shift+S`) | Lossless native project: XM data + Arranger lanes, channel/instrument groups, GRID layouts, Sound Lab / SID recipes, embedded audio, lossless stereo/long PCM (`STRS` chunk), length-prefixed chunks and atomic writes |
| **`.xm`** | Yes | Yes (`F10`) | Standard FastTracker II 1.04. Saving flattens arranger lanes, drops native recipes/groups and downmixes stereo samples (LoomTrak warns before saving); stereo-flag XM samples import as stereo |
| **`.mod`** | Yes | Yes (`Ctrl+M`) | 4-channel ProTracker 31-sample export (flattens lanes, 8-bit samples, downmixes stereo, 64 rows/pattern; conversion notes reported) |
| **`.s3m` / `.it`** | Yes | Converted → XM/project | Scream Tracker 3 / Impulse Tracker (incl. IT2.14/2.15 compression), converted to XM engine on load with import notes; IT stereo samples stay stereo |
| **`.sid` (PSID/RSID)** | Yes | Converted → XM/project | C64 SID voices captured via built-in 6502 player into XM patterns + live SID patches |
| **`.wav` / `.mp3` / `.flac`** | Import (`Ctrl+I` / drop) | WAV (`F11` / `PAT WAV`) | Mono or true interleaved-stereo instrument samples embedded losslessly in `.loomtrak`; GUI WAV captures mixer/limiter; CLI `render` streams straight to disk |

### Troubleshooting & display tips

- **Wayland drag-and-drop:** `minifb` exposes XDND on X11. If dragging files onto the window does nothing on your Wayland compositor, start with `WAYLAND_DISPLAY= loomtrak` (forces XWayland) or use `Ctrl+I` / `F9`.
- **HiDPI / crisp pixel scaling:** pass `--integer-scale` at launch or press `Ctrl+Shift+L` anytime to snap scaling to whole integers with themed borders.
- **Reduced motion:** pass `--reduced-motion` to disable the title marquee and smooth decorative motion.
- **Stuck note / runaway preview:** press `Shift+F8` (Panic / All Notes Off).
- **Non-US keyboard layouts & Unicode text:** text prompts receive OS layout-aware characters via `minifb::InputCallback`, and bitmap text falls back to Latin Extended-A, Greek, Hiragana and symbol glyphs.

For the complete effect table, ProTracker MOD loader/exporter details, limits,
and architecture, see [Building & CLI](BUILDING_AND_CLI.md), the [Reference](REFERENCE.md), or press `F1` (and click `MANUAL`) for contextual help.
