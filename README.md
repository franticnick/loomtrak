# LoomTrak

<img src="assets/icons/loomtrak-128.png" alt="LoomTrak icon: a cyan L, yellow waveform and magenta playhead on a dark rounded tile" width="128" align="right">

**A dual-engine retro tracker for FastTracker II XM and ProTracker MOD modules — built from scratch in Rust.**

[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Documentation](https://img.shields.io/badge/docs-franticnick.github.io%2Floomtrak-blue.svg)](https://franticnick.github.io/loomtrak/)
[![Rust 1.85+](https://img.shields.io/badge/rust-1.85%2B-orange.svg)](https://www.rust-lang.org/)
[![Version 1.1.4](https://img.shields.io/badge/version-1.1.4-informational.svg)](Cargo.toml)
[![Tests: 594 passing](https://img.shields.io/badge/tests-594%20passing-brightgreen.svg)](#testing)
[![Release](https://img.shields.io/github/v/release/franticnick/loomtrak)](https://github.com/franticnick/loomtrak/releases)

LoomTrak fuses the classic **FastTracker II (XM)** and **ProTracker (MOD)**
workflows into one friendly, FullHD-oriented, VGA-style desktop tracker. It
plays XM and MOD modules in real time (and opens Scream Tracker 3 **S3M**,
Impulse Tracker **IT** and Commodore 64 **SID/PSID** files by converting them),
lets you compose and edit patterns,
instruments and samples, arranges songs with a non-destructive per-channel
**Song Arranger**, launches clips in **Live Jam**, and exports to XM, MOD and
WAV — all in a native binary with a small, permissive dependency set.

New to trackers? You do not need a manual to get started: press **`Ctrl+T`** in
the app for the interactive **LoomTrak Academy** tutorial, or follow the
[Quick start](#quick-start) below.

![LoomTrak playing the built-in Neon Circuit demo](assets/screenshots/playing.png)

**Full documentation site:** **[franticnick.github.io/loomtrak](https://franticnick.github.io/loomtrak/)** —
including the complete [MIDI & Launchkey Mini MK3 guide](docs/MIDI_AND_LAUNCHKEY.md).

**Jump to:** [Quick start](#quick-start) · [Features](#whats-inside) ·
[Screenshots](#screenshots) · [Documentation](#documentation) ·
[Building](#building-from-source) · [CLI](#command-line) · [Testing](#testing) ·
[License & terms](#license-terms-and-third-party-software)

---

## Quick start

### Prebuilt packages

Download the latest release from
**[GitHub Releases](https://github.com/franticnick/loomtrak/releases)**:

- **Linux x64:** `.deb` package, `AppImage`, or portable `.tar.gz`
- **Linux ARM64 / Raspberry Pi:** `.deb` package or portable `.tar.gz` (64-bit Raspberry Pi OS / Debian arm64; Pi 4/5 recommended)
- **Arch Linux x64:** `.pkg.tar.zst` package (`sudo pacman -U ...`)
- **macOS:** universal `.dmg` / `app` zip (Intel + Apple Silicon)
- **Windows x64:** Inno Setup installer `.exe` or portable `.zip`

Or build from source below.

### 1. Install prerequisites

- **Rust 1.85 or newer** (edition 2021) — install with [rustup](https://rustup.rs/).
- **Linux build tools and ALSA headers** (for audio output and input), plus `pkg-config`:
  - Debian/Ubuntu: `sudo apt-get install -y build-essential pkg-config libasound2-dev`
  - Fedora: `sudo dnf install -y gcc pkgconf-pkg-config alsa-lib-devel`
  - Arch: `sudo pacman -S --needed base-devel pkgconf alsa-lib`
- A working **X11 or Wayland** desktop session for the window. `minifb` loads
  X11/Wayland client libraries dynamically at runtime.
- **macOS and Windows** are supported by the upstream `cpal`/`minifb` crates,
  but LoomTrak has currently only been tested on Linux.

### 2. Clone, build and run

```bash
git clone https://github.com/franticnick/loomtrak.git
cd loomtrak
cargo build --release
./target/release/loomtrak
```

On Windows the binary is `target\release\loomtrak.exe`. You can also open a
module directly:

```bash
./target/release/loomtrak song.xm
./target/release/loomtrak song.mod
./target/release/loomtrak song.s3m      # Scream Tracker 3, converted on load
./target/release/loomtrak song.it       # Impulse Tracker, converted on load
./target/release/loomtrak song.sid      # C64 SID (PSID), converted on load
./target/release/loomtrak project.loomtrak
```

The app opens with the built-in procedurally synthesized demo song
**“Neon Circuit”**, stopped and ready to play. If no audio output device is
available, playback, VU meters and scopes still move in a silent clock-driven
mode.

### 3. Your first 60 seconds

| Step | What to do |
|---|---|
| 1 | Press **`Space`** (or **`F5`**) to play the demo song — the Pattern view follows the playing order, pattern and row (scrolling pauses follow; **`Ctrl+F`** resumes it). |
| 2 | Press **`P`** or the top-bar **`PAUSE`** button to freeze/resume playback in place. |
| 3 | Press **`Ctrl+T`** to open **LoomTrak Academy**, 10 interactive lessons with **OPEN …** buttons that jump to the editor being discussed. |
| 4 | Press **`F1`** (or the top-bar **`? F1`** button) for visual contextual help on whatever is on screen; dialogs also have a **`?`** button. Click **`MANUAL`** inside `F1` for the full key reference, or open the written [User Guide](docs/USER_GUIDE.md). |
| 5 | Press **`F2`** for Pattern, **`Ctrl+Space`** for edit mode, and **`Enter`** on a cell to open **FX Assist** — pick effects and tweak values without memorizing hex. |
| 6 | Explore **`F12` Orders**, the **`ARRANGER`** Song Arranger (`Ctrl+Shift+M`), and **`JAM`** (`Ctrl+J`) — and try the top-bar **THEME** dropdown or **`Ctrl+Shift+T`** for the nine colour palettes (including **High Contrast**). |
| 7 | Press **`F10`** to save XM, **`F11`** to export WAV (with a progress dialog and Cancel), **`Ctrl+Shift+S`** to save a native `.loomtrak` project, or **`Ctrl+M`** to export a 4-channel ProTracker MOD. |

### Format Comparison Matrix

| Format | Open | Save / Export | What is preserved |
|---|:---:|:---:|---|
| **`.loomtrak` v2** | Yes | Yes (`Ctrl+Shift+S`) | Lossless native project: XM data + Arranger lanes, channel/instrument groups, GRID layouts, Sound Lab / SID recipes, Master FX (`MFX1`), routing/send buses/automation/macros/MIDI learn (`MIXR`), per-song mixer/limiter state (`MIXS`), embedded audio, lossless stereo/long PCM (`STRS` chunk), length-prefixed chunks and atomic save |
| **`.xm`** | Yes | Yes (`F10`) | Standard FastTracker II 1.04 (up to 32 ch, 128 inst, envelopes, ping-pong loops). Saving flattens arranger lanes, drops native recipes/groups and downmixes stereo samples to mono (shows a warning); stereo-flag XM samples import as stereo |
| **`.mod`** | Yes | Yes (`Ctrl+M`) | 4-channel ProTracker 31-sample export (flattens lanes, 8-bit samples, downmixes stereo to mono, 64 rows/pattern; conversion notes printed/shown) |
| **`.s3m` / `.it`** | Yes | Converted → XM/project | Scream Tracker 3 / Impulse Tracker (incl. IT2.14/2.15 compression), converted to XM engine on load with import notes |
| **`.sid` (PSID/RSID)** | Yes | Converted → XM/project | C64 SID voices captured via built-in 6502 player emulator into XM patterns + live SID patches |
| **`.wav` / `.mp3` / `.flac`** | Import (`Ctrl+I` / drop) | WAV (`F11` / `PAT WAV`) | Imported as mono or true interleaved-stereo instrument samples (stereo L/R kept untouched, embedded losslessly inside `.loomtrak`); GUI export captures mixer/limiter mixdown; CLI `render` streams straight to disk |

### Quick Tips & Troubleshooting

- **Stuck note or runaway preview:** press **`Shift+F8`** (Panic / All Notes Off) to immediately silence every voice and preview.
- **HiDPI / crisp pixel scaling:** pass **`--integer-scale`** or press **`Ctrl+Shift+L`** anytime to toggle whole-integer framebuffer scaling with themed borders vs. aspect-fit stretching.
- **Reduced motion:** pass **`--reduced-motion`** to disable the scrolling title marquee and smooth decorative motion.
- **Wayland drag-and-drop:** `minifb` exposes XDND on X11; on Wayland compositors where dropping files onto the window does not register, launch with `WAYLAND_DISPLAY= loomtrak` (forces XWayland) or use `Ctrl+I` / `F9`.
- **Non-US keyboards & Unicode text:** text inputs use OS layout-aware character callbacks (`minifb::InputCallback`), and bitmap rendering includes Latin Extended-A, Greek, Hiragana and symbol fallback glyphs.
- **New workflow shortcuts:** **`Ctrl+Shift+U`** clones/makes the current pattern unique, **`Ctrl+Enter`** jumps to the instrument under the cursor, and in GRID **`Ctrl+Delete`** removes the selected column while **`Ctrl+Shift+Left/Right`** reorders it.

---

## What's inside

- **Dual-engine identity** — the top bar shows and toggles the frequency
  engine: **`XM-LIN`** (FT2 linear periods) or **`PT-AMI`** (ProTracker/Amiga
  periods). XM files open with the XM engine and MOD files with ProTracker;
  switching applies to the song, pattern, preview, Jam, WAV and CLI renderers.
- **FT2-style replayer** — 32 channels, tick timing (`2.5 / BPM`), linear and
  Amiga period tables, 8/16-bit samples, forward and ping-pong loops,
  volume/panning envelopes with sustain/loop/fade-out, auto-vibrato, and the XM
  effect set (`0`–`F`, `G`, `H`, `K`, `L`, `P`, `R`, `T`, `X`) including
  volume-column commands. The mixer uses 4-point cubic interpolation,
  constant-power panning and a transparent lookahead peak limiter (2 ms
  lookahead, 0.98 ceiling, 80 ms release, fully linear below the ceiling);
  output defaults to unity gain with 0–200% master and per-channel mixer
  faders.
- **FullHD-ready resizable VGA UI** — a 960×540 logical 16:9 canvas that opens
  at 1920×1080 and scales with aspect-fit letterboxing to any window size. A
  persistent right sidebar keeps a scrollable **INSTRUMENTS** list (all 128
  slots with names and sample counts, click/wheel to select, double-click an
  instrument or group header to rename it, plus header **+**/**-**
  buttons — **+** opens an Add Instrument chooser (new blank slot, import audio as
  new instrument, Starter Kit, five built-in drum kits as instruments/groups, or a
  new LOOM3 instrument from any built-in/custom LOOM3 preset)
  and **-** clears the selected instrument(s) (pressing **Del** with the list
  focused, or on `F3` with no envelope point selected, opens the same
  confirmation); **Shift-click** selects a contiguous range and **Ctrl-click**
  cherry-picks individual rows for multi-delete — handy for reading module-author
  messages; deck **ORDER** list and `F12` handle song order), a
  10-channel **Mixer** with **VOL / PAN / WID** strip modes (volume 0–200%,
  pan/balance 0–255 with 128 = centre, stereo width 0–200% where 0 = mono and
  100 = normal), **M** (mute) and **S** (solo) buttons plus a **MSTR**
  master-output strip (mixer and limiter state are stored per song in
  `.loomtrak` `MIXS` chunks and loaded with the song), a
  clickable **AUDIO** strip (calm DSP load bar, held pre-limiter peak in dBFS,
  limiter-hit `L` and hard-clip `C` counters) opening an **Audio Monitor &
  Limiter** dialog with limiter ON/OFF, ceiling presets (-0.2/-1/-3/-6 dBFS),
  manual `MSTR -5%`, counter reset, an output device picker (`D`), a live
  buffer-size chooser (`B`; AUTO/512/1024/2048/4096 frames) and a MIDI record
  offset, and a
  context **Inspector** visible on every screen, including always-visible **UNDO/REDO** buttons with history counts. Every scrollbar supports
  click-to-jump, thumb dragging and mouse wheel. A top-bar **`? F1`**
  button opens contextual help from anywhere.
- **Contextual visual help (`F1` / `?`)** — Bitwig-inspired overlay that
  explains exactly what is on screen: an annotated schematic with numbered
  pins, a plain-language legend for every region, and key/mouse shortcuts.
  Clicking any map pin or guide row (or pressing `1-9`) opens a deeper detail
  page with expanded explanation, how-to steps, related areas, full shortcuts
  and a tip; related entries are clickable and `Esc`/`Backspace` steps back to
  the topic map. F1 always reflects the active top tab (or dialog, with **TAB
  HELP** to jump to the underlying tab's guide). Works on all 10 screens and
  every dialog (each dialog header has a **`?`** button); opening help
  preserves the dialog underneath, `Esc`/`F1` returns, and
  `Left`/`Right`/wheel browse topics. Click **`MANUAL`** inside `F1` to open
  the full static key reference without leaving your editor (`Esc`/`BACK`
  returns).
- **Pattern editor** — 8 channels × 34 rows at a time (plus a spanning group banner and toolbar) with a horizontal channel
  scrollbar for up to 32 channels, piano-key entry, key-off, hex editing,
  edit/keyjazz modes (starts in safe JAZZ/audition; `Ctrl+Space` toggles EDIT, `Space` toggles play/pause, `Shift+Space` restarts the current pattern from row 0, `F5` plays from start); EDIT = step entry when stopped,
  REC = live record while playing, with distinct toolbar/border indicators), subtle alternating channel-lane backgrounds, beat-row background bands every 4 rows (slightly stronger on every 16-row bar), per-channel VUs, global undo/redo, automatic centered playback follow that scrolls the pattern stream continuously in pixel steps (dimmed neighbouring patterns above/below keep song loops rotating seamlessly; `Ctrl+F` toggles follow, and scrolling the pattern or clicking an order pauses it until `Ctrl+F` re-enables it),
  block selection with mouse drag (auto-scrolls at grid edges), clicking/dragging
  the hexadecimal row numbers for whole lines across all channels, clicking a
  channel header for its whole track, or `Shift+Arrows`; selections are framed
  with a bottom-right **Loop?** checkbox and **▼ / ▲** transpose buttons — tick
  **Loop?** and press **F5** to loop-preview those rows/channels, click
  **PLAY SEL** / right-click the grid (also loops the block and auto-ticks
  **Loop?**; cell-block selections keep unselected channels silent, row-line
  selections play all channels), or use **▼ / ▲** to
  transpose the selected notes by one scale step while `LOCK` is on (else ±1
  semitone; **Shift+click** transposes a full octave).
  When playback is stopped or paused, clicking a cell auditions that channel's
  note with its volume column, effect/parameter, envelopes and auto-vibrato
  (only that channel; the row is held and the preview auto-stops after about
  1.3s; while paused, clicking another row (or moving the cursor) moves the
  paused position there, so Space/PAUSE resumes from that row instead of the
  row where it was paused; clicking while actively playing never interrupts
  the song), plus
  copy/cut/paste, linear interpolation (`Ctrl+E`),
  transpose shortcuts, Renoise-style **edit step** (`Ctrl+1`–`9`/`0`,
  `Ctrl+-`/`=`, 0–64 rows), **insert/delete row** (`Insert`, `Shift+Delete`),
  and **live recording** (`REC` button or `Ctrl+R`) that captures MIDI and
  computer-keyboard notes at the playing row while the song or pattern plays,
  with a soft red-tinted playhead band centered across the grid.
  Whole-track copy/cut/paste (`Ctrl+Shift+C`/`X`/`V`) and a copy scope filter
  (`Ctrl+Shift+F`: all fields, note+instrument, or note only) make reusing
  tracks fast. A clickable pattern toolbar exposes TOOLS, edit STEP, WRAP,
  REC, copy scope, CHORD + chord-type drop-up, EDIT and UNDO/REDO controls;
  **Pattern Tools** (`Ctrl+P`) add Fill
  Down, Reverse, Fade In/Out, Echo, logarithmic interpolation, seeded Humanize
  (velocity + `EDx` timing + pan) and rule-based Groove (swing/accent/ghost); pattern wrap
  continues step entry into the next order; chord mode (`Ctrl+H`) spreads
  entered/live notes across channels. Top-bar **PAT WAV** (or `Ctrl+Shift+W`)
  exports just the current pattern as WAV.
- **Channel groups (`.loomtrak`)** — group contiguous channels into named,
  collapsible Pattern-editor groups. Select a channel block (or put the cursor on
  a channel) and press `Ctrl+G`; click the group banner to select it and click
  its arrow (or `Ctrl+Shift+G`, or `Enter` when selected) to collapse/expand;
  `R` renames and `Del` ungroups. Collapsed channels are hidden and cannot be
  edited; navigation skips them. Expanded groups take no column of their own:
  their channels stay side by side and a spanning banner above them carries the
  group name, GRID badge and a live 5-segment aggregate meter, while member
  columns get the group's accent tint, header stripe and bracket rails;
  collapsed groups show a single header lane with a vertical LED meter. Groups
  are non-destructive metadata stored only in `.loomtrak` projects (ignored by
  XM/MOD export) — no extra channels or mixer controls.
- **Instrument groups (`.loomtrak`)** — organize contiguous instrument slots in
  the sidebar into named, collapsible groups. Shift-click a range in the
  **INSTRUMENTS** list (Ctrl-click toggles cherry-picked rows for multi-delete
  with `Del`; Esc clears) and press `Ctrl+G` on the Instrument screen (or with a
  sidebar range selected anywhere); click a header to select it and click its
  arrow or `Ctrl+Shift+G` to toggle; double-click a header to rename it directly
  from the INSTRUMENTS list on any screen. With a header selected on the
  Instrument screen (`F3`), `Enter`/`Space` toggles, `R` also renames and `Del`
  ungroups (these keys do not hijack Pattern/Sample editing). Collapsed members are hidden and
  navigation skips them. Stored as an `IGRP`
  chunk in `.loomtrak`; independent of channels and ignored by XM/MOD export.
  The built-in Neon Circuit demo starts with `DRUMS`, `SYNTH` and `ACCENTS`
  groups expanded so the feature is visible immediately.
- **Drag & drop audio instruments (WAV, MP3, FLAC)** — drop one or more
  `.wav`/`.wave`, `.mp3` or `.flac` files (or a folder of supported audio files)
  from Finder, File Explorer or a Linux file manager onto the LoomTrak window to
  add them as new instruments. MP3 is decoded by pure-Rust `sori-mp3-dec` and
  FLAC by pure-Rust `claxon` (both MIT/Apache-2.0, no C libraries); stereo files
  import as true interleaved stereo samples (L/R untouched) and imported audio
  has no frame cap (XM/MOD exports truncate to the legacy 131,070-frame limit
  and downmix stereo to mono; `.loomtrak` keeps the full audio).
  Each file fills an empty slot (the selected slot first if it is empty),
  becomes a one-sample instrument mapped to all notes, and names itself from the
  filename; a multi-file drop prompts **SEPARATELY** or **GROUPED** (the grouped
  path also creates a sidebar instrument group named after the folder), and is
  one undoable change. Samples are copied into
  the module and embedded losslessly in `.loomtrak` projects (stereo stays
  stereo; XM saves downmix to mono), so projects stay self-contained and keep
  working if the original audio files are moved or deleted. The sample Import browser also accepts these formats and supports
  multi-select (Ctrl/Shift-click, Space, Ctrl+A); Add Instrument import can
  create one instrument per selected file and group them in the sidebar. Native drops
  are supported on X11 (XDND), Windows (`WM_DROPFILES`) and macOS
  (`NSDraggingDestination`); Wayland-native minifb sessions currently have no
  external drop hook. Dropping a song or project (XM, MOD, S3M, IT, SID,
  `.loomtrak`) opens it like File > Open, prompting first for unsaved changes;
  audio files dropped in the same gesture are imported into the new song.
- **In-app recording & resampling** — the Sample child editor has a zoomable **waveform workspace** (time ruler, loop/selection lanes, zoom 1×–64×, wheel scroll / Shift+Wheel zoom / `-`/`+`/`0`/`[`/`]`, live playhead) and a tabbed **SAMPLE INSPECTOR** (EDIT / LOOP-FX / PARAMS / INFO) so operations are grouped instead of crowding the screen. **Record** captures CPAL mic/line-in/wave with a cleaned-up card dialog (live L/R + time cards, remembered input device, **SLICE AFTER** default ON to open the Slice planner on the take) into a new or current instrument; **Render** bounces the current pattern, one soloed channel, or the whole song through the live mixer/arranger at stereo 44.1 kHz (optional normalize, 2:00 cap). **Slice** opens a planner with waveform marker preview and Transient / Beat Grid / Equal Parts / Manual modes, region selection, continuous sensitivity knob/max slices/step/parts, normalize, zero-crossing snap and edge fades, plus slice audition (Space plays all slices with a live playhead; click a slice bar segment or waveform slice to select and hear one; Delete or **REMOVE SLICE** drops the selected slice immediately, skipping its region and renumbering the rest). Output can be one merged instrument (sample map from C-4, pitch-compensated), an **Instrument Group** with one instrument per slice (optionally creating a **GRID** and jumping straight to it), or **Split into Layers** replacing the selected layer with one layer per slice inside the same instrument — all one undo step. Every result is an ordinary embedded sample stored losslessly in `.loomtrak` (XM/MOD exports downmix/truncate as usual).
- **GRID (`F4` / `Ctrl+Shift+B`)** — a non-destructive 16-step view over
  ordinary channel lines, laid out like a tracker: instruments are columns
  left-to-right and time runs top-to-bottom. The redesigned **GRID SETUP**
  screen builds a new GRID from audio directly: **RECORD AUDIO -> SLICE -> GRID**
  (`R`) captures a take as a new instrument and opens Slice locked to
  Instrument Group + Create GRID, while **SLICE SAMPLE -> GRID** (`S`) does the
  same for the currently selected audio sample/recording (both honor the target
  start channel and return to setup on Esc). Below are clickable **INSTRUMENT
  GROUPS** (including sliced `Recording SLC` groups) and a three-part sound
  library: a wide **LOOM3 ACID** panel with all ten built-in **LOOM3 presets**
  as clickable cards (**Classic, Deep Sub, Square, Scream, Hard Acid, Liquid,
  Sub Drive, Slow Sweep, Rubber Glide, Bright Pluck**), **ACID SEQUENCER [A]**
  and **ALL PRESETS [L]** (built-in + custom LOOM3 preset picker that creates
  a GRID), beside compact **DRUM KITS** and **SID KITS** columns (four live
  ChipTune/SID kits plus the **CUSTOM [C]** builder for 2–16 marked SID
  presets), and **EXISTING GRIDS** tabs. `+ GRID` reopens setup,
  and `<`/`>`/`Tab` or edge Left/Right switch units. The setup **TARGET CHANNELS** selector (`<` / `>` or
  Left/Right; **AUTO**/Home resets) chooses the start channel; default is AUTO
  append after the last channel. Attaching to existing channels is
  **non-destructive**: pattern
  cells, existing channel groups and arranger lane overrides are left
  untouched, and existing notes in the span simply show as steps. If the span
  has no overlapping channel group, a matching collapsible channel group is
  added for Pattern view (kept in sync as columns extend/detach). A span overlapping another
  GRID is refused (up to CH32); missing trailing channels are added empty only
  when the range runs past the current end. Columns map 1:1 to consecutive
  channels in instrument-slot order (kits put Kick leftmost and Cymbal
  rightmost, every sound on its own channel); headers read `CHxx-II` (channel +
  default instrument slot). Columns extend/detach at the right end without
  deleting channels or data (`+ COL` attaches the next channel; `- LAST`
  detaches the column, and removing the final one removes the GRID unit). The
  floating **SOUND PALETTE** popup opens on right-click near the pointer and
  lists the distinct instruments bound to the GRID's columns as color swatches,
  plus an **OFF key-off** tile for stopping sustained notes (SID/pads):
  hover a swatch to audition that sound, click it to select that paint color
  and close the popup (Esc, right-click or clicking outside also closes), or
  click **OFF key-off** to paint key-off cells, then paint into cells. A plain click paints an empty cell, selects/keeps a lit
  cell that already matches the selected color+pitch (so it can be edited
  without deleting it), and repaints a lit cell of another color/pitch while
  keeping velocity and effect; double-click clears a cell and dragging paints a
  stroke with one step undo. Lit cells, bars and column headers take the
  instrument's color, while the info strip shows the active `PAINT` color. The
  **NOTE** button opens a visual note &
  scale picker: pick root/scale (click the SCALE value for a dropdown of
  Chromatic, Minor, Major, Dorian, Penta Min/Maj) and octave (or **OFF** for a
  key-off command), hover a note to audition the active sound at that pitch,
  click to set the pencil pitch (AUTO follows the column root); piano keys snap
  to the active scale and the key/scale persists per GRID in `.loomtrak`
  projects. The **FX** button (or Shift+Enter) opens FX
  Assist for the selected cell with non-destructive draft audio preview
  (auto-audition on change, TEST / Space loop, AUTO toggle); effect codes show
  as cell badges and in the selected-cell strip, and FX travels with block
  moves.
  Steps write ordinary pattern cells: per-step velocity levels 1–8 live in the
  XM volume column (bar width), piano keys write real notes, and **ROOT** sets
  each column's default/root note; velocity/note edits preserve existing
  instruments, and copy/paste and rhythm transforms carry each hit's instrument
  and effect. Ten columns fit
  on screen at once; wider grids scroll horizontally (Shift+wheel, horizontal
  scroll, or moving the selection); pages navigate 16-row bars; Shift+drag (or
  Shift+arrows) selects a beat block, Ctrl+C/X/V copies/cuts/pastes it, and
  left-clicking another cell pastes the copied block there (Esc clears
  selection). Rhythm tools target the selection or current column: **Ctrl+E**
  opens a Euclidean/random-fill generator dialog, Ctrl+Up/Down rotate in time, F
  flips time, O inverts, Ctrl+Left/Right mirror columns, and Ctrl+D duplicates
  the block to the next page; every edit is undoable and XM/MOD
  export/playback work unchanged. Pressing PLAY/F5 on GRID
  loop-previews the current 16-step page with only the **active** GRID
  instrument's channels audible (STOP ends it). F6/PTN or **PLAY PAT** loops the
  full current pattern with all channels; F7 plays the song from the cursor.
  GRID setup, root notes and per-GRID key/scale are stored in `.loomtrak`
  (`GRID` for one unit, `GRDS` for multiple); palette membership follows the
  column instruments and colors are derived from the instrument slot, so no
  extra palette state is stored.
  XM/MOD export keeps resulting notes, instruments, volume columns and channels
  and drops the view binding.
- **FX Assist (`Enter`)** — a retro effect picker/editor overlay for all 40
  effect entries (38 XM commands plus SID `Yxx` pulse-width and `Zxx`
  filter-cutoff automation). Browse by name and category, use sliders,
  steppers, quick chips, presets, mouse wheel or keyboard, and see the
  resulting hex byte and plain-English summary before applying. Every write is
  undoable.
- **Instrument & layer editors (F3)** — instruments hold up to 16 mixed
  **layers**: imported audio samples, generated **Synth / Drum / FX** layers and
  live **SID** patch layers can coexist in one instrument. F3 is organised as a
  full-width **instrument bar** (INS number, prev/next, name + **Rename INS**,
  **New INS**, **Dup INS**, **Starter Kit**), a left **INSTRUMENT** panel with
  **ENVELOPE** and **MAP** tabs, and a right **layer workspace** with a 16-slot
  vertical **LAYERS** list, action toolbar (**New**, **Import**, **Record**,
  **Name**, **Dup Layer**, **Delete**, **To New INS**) and an adaptive layer
  inspector. The ENVELOPE tab has 12-point volume/panning envelopes with mouse
  editing (click-drag points; right-click removes a point), sustain/loop flags,
  fade-out and auto-vibrato; the MAP tab holds the framed 96-note sample map
  (click cycles, drag paints, **MAP ALL** fills; yellow digits mark the selected
  sample, subtle blue frames mark other mapped notes, unmapped cells stay dim).
  `PgUp`/`PgDn` switch ENVELOPE/MAP tabs. Audio layers show volume, finetune,
  panning, relative note, loop mode/start/length, bits and frames with **EDIT
  SAMPLE [Enter]**; generated/SID/Loom3 layers show a patch summary plus mix
  fields and **EDIT PATCH [Enter]** (Sound Lab). Click a layer to preview it,
  double-click (or press `Enter`) to open its type-appropriate editor —
  Synth/Drum/FX/SID open the parameter/preview dialog, audio layers open the
  Sample child editor (`BACK`/F3 returns). **New** opens a type chooser
  (Synth/Drum/FX/SID/LOOM3) and then the matching layer editor, or **RECORD**
  captures mic/line-in as a new layer in the current instrument with Slice
  After armed; a first sample added to an empty instrument maps all notes
  automatically. Slicing a layer offers **SPLIT INTO LAYERS** to replace it
  with one layer per slice inside the same instrument, and the Slice dialog
  auditions slices (Space plays all slices; click a slice bar segment to
  select and hear one; Delete or REMOVE SLICE drops the selected slice before
  applying).
  Instrument, sample, envelope, order, arranger and song-setting edits
  all join the global undo/redo history (`Ctrl+Z` / `Ctrl+Y` / `Ctrl+Shift+Z`) with
  labeled status messages (e.g. `Undo: reverse sample`). The F3 instrument bar
  **Starter Kit** button opens a scrollable 20-row picker of the 28 procedurally
  synthesized sounds (drums, bass, leads, pads/keys, FX): click a row or wheel
  to select and preview it, then **ADD LAYER [Enter]** appends it as an audio
  layer in the current instrument; **Add Instrument** can still load the full 28-instrument
  bank into slots 01–28, and `loomtrak samplepack DIR` exports it as WAVs
  (mono/stereo matching each sample; the current kit is mono) + `starter.xm`. **Sound Lab** (`Ctrl+Shift+D`; opened by New or double-clicking
  a generated/SID/Loom3 layer) is the context-aware
  layer/instrument designer with retro pixel-art **rotary-knob faceplates** across
  all five engines — Synth, Drum, FX, **ChipTune/SID**, and **Loom3** diode-ladder
  acid bass — with a type-filtered preset browser (74 presets: 14 Synth, 14 Drum,
  12 FX, 24 SID, 10 Loom3; click to preview, drag or wheel knobs). Piano keys
  audition the current sound like in Pattern (`Z-M` / `Q-U`, release to stop;
  `Shift+Up/Down` changes the preview octave). LOOM3's
  expanded voice adds filter attack, amp decay/release, key tracking, glide
  time, accent decay, pre-filter drive, pulse width and a sine sub oscillator
  alongside waveform/tuning/cutoff/resonance/env-mod/decay/accent/drive.
  Custom sounds can be saved as named user presets (`SAVE PRESET [P]`) and appear
  alongside built-ins in Sound Lab and the GRID LOOM3 preset selector/list.
  In **`F4 GRID`**, the **LOOM3 ACID** setup panel creates a standalone
  1-channel bassline sequencer from any of its ten preset cards, **ACID
  SEQUENCER [A]** (Loom3 Classic) or **ALL PRESETS [L]** (built-in + custom
  picker), with 6 live rotary knobs, a **`< preset (i/N) >`**
  header selector (arrows cycle built-in + custom presets; click the preset name
  or press `I` for the full list), `NOTE`/`OCT`/`GATE`/
  `ACC`/`SLD`/`CUT`-`RES` lanes, and `RAND`/`MUT`/rotate/transpose tools while
  keeping top-to-bottom pattern playback intact. Piano keys write the selected
  step and audition it through the live Loom3 patch (hold/release), and **`K`**
  toggles **KEY JAM** to play melodies through the Loom3 voice without editing
  steps. Its vertical **`STEP`** view lays
  up to four 16-step pages out side by side (`PAGE 1`..`PAGE 4`): edit any page by
  clicking or drag-painting, page headers select and preview just that page,
  arrow keys flow across pages, and `PLAY` previews all pages sequentially. Click the GRID title in either
  GRID view to open a list of existing GRID instruments; every GRID also shows
  clickable **`L3`** (orange) / **`GR`** (cyan) header badges in Pattern view
  to jump straight into `F4 GRID`.
  On an empty slot it creates a **new instrument**; on a generated/SID layer it
  reopens and **edits that layer in place** (with `SAVE AS NEW` and explicit
  `ADD LAYER` paths). Synth/Drum/FX/SID layer recipes persist in `.loomtrak`
  (`SNDG` chunk) so layers stay non-destructively editable; imported/audio
  samples open read-only with a shortcut to the Sample editor.
  The ChipTune model (clean-room MOS 6581/8580 voice via the MIT `sidera` core)
  installs a regular tracker instrument that plays live with waveform combos,
  PWM LFO, ADSR, ring modulation / oscillator sync (with a tunable internal
  modulator oscillator), resonance/filter modes, filter-envelope sweeps and
  `Yxx`/`Zxx` pattern automation; `.loomtrak` stores live SID layers as
  editable Sound Lab recipes (`SNDG` chunk, with `SIDI` retained for legacy
  instrument-level patches), while XM export bakes 16-zone 16-bit multisamples
  and MOD export bakes one C-4 sample (approximate). WAV render is exact. On `F3`, the bottom
  **LAYER PREVIEW** panel has a shaded loop region, two-tone waveform, yellow
  draggable playhead and **PLAY/PAUSE [Space]**: LMB click/drag on the
  waveform moves the playhead (seeking live while playing, or moving the
  paused needle), and Space toggles play/pause from that position; clicking a
  layer cell in the F3 **LAYERS** list or an instrument row in the sidebar
  **INSTRUMENTS** panel selects and previews its audio from the start (clicking
  another switches; double-clicking a layer, pressing `Enter`, or clicking
  **EDIT** on the preview strip opens its editor). The Sample child editor
  (opened from an audio layer) shows the same live/paused playhead on its waveform editor and has **BACK [F3]** plus a header **PLAY/PAUSE [Space]**
  button; stereo samples draw stacked cyan L / green R waveform lanes and expose
  **Mono**, **Swap**, **To M/S**, **To L/R**, **Narrow** and **Widen** mid/side
  tools plus stereo RMS/correlation stats; the header also has **Record** and
  **Render**, while **Trim** and **Slice** (the Slice Sample planner) sit in the tabbed **SAMPLE INSPECTOR** together with loop/stereo tools, numeric params and stats. Piano keys
  audition the selected sample, and edits restart an active preview so the
  result is heard from the start.
- **MIDI keyboard input** — USB/MIDI keyboards are detected automatically at
  startup (all available input ports); top-bar **RESCAN** (or `Ctrl+Shift+R`)
  reconnects devices plugged in later without restarting. Notes preview the selected instrument or
  sample, apply envelopes/auto-vibrato, and step-record into the pattern when
  EDIT is on in the note column; arm **REC** (`Ctrl+R`) to live-record while
  playback runs. Each MIDI event's arrival time is carried to the UI and mapped
  back to the row where it was played, with output-latency compensation plus a
  user **REC OFFSET** (`-`/`+`/`0` in the Audio Monitor, persisted). Sustain
  pedal (CC64) is supported, and released live notes write `OFF` at the release
  row. Use `--no-midi` to disable MIDI input.
- **Novation Launchkey Mini integration** — auto-detected and configured for
  DAW mode: Play/Record/Scene/Stop-Solo-Mute buttons, Shift+track navigation,
  mixer pads with **multicolor RGB LED feedback** (mute, solo, stop, Jam clip
  and drum-pad states), and 8 mapped knobs (Tempo, live **Swing**, Speed,
  Global Volume, Edit Step, Instrument, Channel, Order). Hold Launchkey Shift
  for **Master volume** (knob 4) and the selected channel's **mixer fader**
  (knob 7). Drum-layout pads play/record notes; built-in Arp, Fixed Chord,
  Transpose and Octave feed notes normally.
- **Automation & expressive depth (Orders → `ROUTE`)** — a dedicated **ROUTING & AUTOMATION**
  modal with four tabs: **CHANNELS** (per-channel **SEND A → Delay** and
  **SEND B → Reverb** levels, per-channel low-pass **FILTER**, and sidechain
  **DUCK** triggered by a source channel's note-ons with depth/release),
  **BUSES** (shared wet-only Delay and Reverb returns with sync/free time,
  feedback, tone, size/damp/pre-delay and return level), **AUTOMATION**
  (song-timeline **Volume / Pan / Filter / PWM** envelopes with linear
  breakpoints over absolute song rows) and **MACROS** (eight macro controls
  writing all 12 Master FX knobs, sends, channel filter, bus return or duck
  depth). Every edit is live and undoable and persists in `.loomtrak` `MIXR`
  chunks. All 12 **Master FX** knobs support **MIDI learn** (`Left`/`Right`
  select, `L` arms learn for the next CC, `U` clears; macros can learn too),
  and learned CCs work with the dialog closed. The same features are exposed
  to AI/MCP via `get_routing`, `set_routing` and `set_automation`.
- **Song Arranger (`ARRANGER`)** — per-channel lanes let you
  reuse a channel column from another pattern (`*P03`), keep the slot's
  **Primary** pattern (`P00`), or silence it (`OFF`). Layer songs without
  duplicating whole patterns; **To Pat** materializes a slot into a new pattern.
  Lanes play in Song, Jam and WAV renders; native **`.loomtrak` projects**
  preserve them non-destructively, while XM/MOD export flattens them. Each
  channel header shows routing flags (`A`/`B`/`F`/`D`) plus **`ROUTE`**
  (opens Routing for that channel) and **`PAN`** (quick pan popup) buttons.
- **Live Jam clip & stem launcher (`Ctrl+J`)** — color-coded clip grid (40
  clips/page) with live progress bars, `NEXT IN Xr` quantize countdown,
  active-channel dots, **`Q:PAT/16r/32r/NOW`** launch quantization (`Shift+Q`),
  **`LOOP`/`SEQ`** auto-chain (`Shift+C`), **Capture Performance**
  (`CAP`/`APPLY`/`CLR`, `Shift+R`/`Shift+A`), **`STEMS`** scene × channel live
  mute/launch matrix (`Tab`), dynamic **`SCALE PADS N`** / **`FREE PADS 12`**
  strip matching the scale's note count, and `Ctrl+1–0`
  clip hotkeys (`Ctrl+Shift+1–0` launches immediately).
- **Visualizer (`Ctrl+K` / `VIS` tab)** — zero-crossing-triggered
  **oscilloscopes for every channel** (click one to mute it), a 40-band **LED
  spectrum analyzer** (2048-point FFT, 30 Hz–18 kHz, falling peak caps), and a
  mid/side **stereo vectorscope** with a phase **correlation meter**. Click the
  deck's **SCOPE** box on any screen to flip it to a mini spectrum.
- **AI Assist & MCP server** — click the cyan **`AI`** button in the top tab
  bar (or press `Ctrl+Shift+I`) for the retro VGA **AI Assist** modal: streaming
  chat with quick prompts, live tool/token progress and up to 10 tool rounds
  against any OpenAI-compatible endpoint (**Ollama**, **llama.cpp**,
  **LM Studio**, **OpenAI**, **OpenRouter**, compatible servers) with one-click
  **`SCAN LOCAL AI`** discovery. Edits run on a background thread against a
  song snapshot plus the live mixer/limiter state and land as a single undo
  step (`Ctrl+Z`). File-writing tools (`save_song`, WAV/MOD/stems/MIDI export)
  always pause for an explicit **`ALLOW`** / **`DENY`** confirmation showing
  the destination path before touching disk. The API key is
  stored owner-only in the OS config dir (`ai_config`, mode `0600`) or read
  from `LOOMTRAK_AI_API_KEY` / `OPENAI_API_KEY`, is never passed on a command
  line, and remote endpoints require `https://`. The same tool layer powers
  the **MCP server** — `loomtrak mcp --live` attaches external agents to the
  running GUI via a loopback-only token-authenticated bridge, while `--new` /
  `--file PATH` run headless — exposing **84 music-semantic JSON-RPC tools**
  for song inspection, `create_starter` templates, scale/degree/roman-numeral
  harmony helpers (`get_scale`, `write_progression`, `set_grid_scale`),
  deterministic seeded melody/bass/arp/chord/motif generators
  (`generate_melody`, `generate_bassline`, `generate_arp`, `generate_chords`,
  `develop_motif`), atomic validated pattern writing (`write_track` with
  bar/beat addressing, degrees/roman chords, chords, lengths/auto-OFF and
  dry-run), symbolic composition critique and melodic feedback
  (`analyze_composition`/`critique_song` + `critique_melody`), mixed-layer
  sound design (`add_layer`/`edit_layer`/`remove_layer`, `apply_motion_recipe`,
  isolated `analyze_timbre`),
  role-tagged `list_presets`, drum-kit mapping and `get_grid`/`generate_drums`
  programming, guided iterative composition (`get_agent_guide`),
  deterministic offline analysis (LUFS/true peak/crest,
  10-band & 1/3-octave spectrum, per-channel masking conflicts, clipping and
  limiter events, stem-vs-master comparison, arrangement energy), audio-aware
  feedback with actionable suggestions, scale-lock-aware transpose, groove/
  humanize (velocity + `EDx` timing + pan) and batch transforms, arrangement
  building/editing, GRID / LOOM3 acid lines, Sound Lab / SID / LOOM3 sound
  design, stereo-aware sample import/edit/auto-trim/transient slicing/
  render-to-sample, multi-instrument removal, mixer, Master FX, channel routing/send buses/sidechain ducking/automation lanes/macros, transport,
  MIDI file generation and WAV/MOD/stems export. Every mutating call is
  deterministic and undoable; read-only analysis never pushes undo. See
  [AI & MCP guide](docs/AI_AND_MCP.md).
- **Colour themes** — 9 built-in palette presets: **Classic VGA** (default,
  unchanged), **Green Phosphor**, **Amber Phosphor**, **Cobalt**, **Royal
  Blue**, **Graphite Orange**, **Steel Teal**, **Lagoon** and **High Contrast**
  (colourblind-safe). Click the top-bar **THEME** button for a dropdown of all
  nine, or cycle with `Ctrl+Shift+T`; interactive changes are saved and
  restored on the next launch, or start with `--theme NAME` for a single
  launch. Presets are original palette interpretations with
  neutral names — no logos, fonts, artwork or UI layouts are copied, and
  LoomTrak is independent of any classic hardware or tracker rights holders.
- **Song dialog & folder browsing** — click the song title in the top bar to
  open the **SONG / SONGS IN FOLDER** dialog (also for unsaved songs) with
  **OPEN...**, **NEW SONG**, **SAVE**, **SAVE AS XM**, **SAVE PROJECT**,
  **EXPORT WAV**, **EXPORT MOD** and **PAT WAV** actions plus the folder song
  picker: click any row to load it (unsaved songs list the last folder), or use
  `Ctrl+PgUp` / `Ctrl+PgDn`, the `<` / `>` buttons just before **PLAY**, or
  **< PREV** / **NEXT >** in Song Info (`I`) to step through every supported
  module/project in the same folder (wraps around; position shown in Song Info
  and the status bar; unsaved changes are confirmed first). If a song is playing
  when you step or pick, the new song starts playing too (same Song/Pattern/Jam
  mode; paused or stopped stays silent).
- **Instant order jumps & `F12 SONG` / `ARRANGER`** — **`F12 SONG`** focuses on
  song settings, exports (**MIDI**, **ANALYZE**, Exp MOD/WAV, Pat WAV), and **Pattern Usage** (counting effective lane
  usage; double-click opens a pattern in `F2`). **`ARRANGER`** (`Ctrl+Shift+M`)
  owns all slot/order/lane arranging with double-click `SLOT` play, vertical
  scrollbar, `+New`/`Dup`/`Del`/`Up`/`Dn`/`Copy`/`Cut`/`Paste`/`Paste Below`,
  and a right-click `SLOT` menu. While playing, double-click an order in the
  deck `ORDER` list or `ARRANGER` `SLOT` column to jump immediately. The
  expanded deck ORDER panel uses the full right side of the deck as a compact
  Arranger-style lane grid (`Pxx` primary, `*Pxx` override, `OFF`) with a
  horizontal scrollbar for wide modules; left-click a lane cell to increment
  its pattern number, right-click to decrement it. Footer buttons `+`/`-`
  (add/remove order), `N` (new pattern + order) and `P-`/`P+` (assign
  previous/next pattern) remain available.
- **Files & export** — load XM, 31-sample ProTracker MOD, Scream Tracker 3
  **S3M**, Impulse Tracker **IT** (including IT 2.14/2.15 compressed samples),
  Commodore 64 **SID/PSID** files and `.loomtrak` projects; S3M/IT/SID are
  converted into the XM engine on load (effects, envelopes, sample maps and
  channel panning are translated; SID player frames become patterns with live
  ChipTune/SID voices and `Yxx`/`Zxx` automation; see
  [S3M and IT import](docs/REFERENCE.md#s3m-and-it-import) and
  [SID import](docs/REFERENCE.md#sid-psid-import) for what is approximated;
  conversion notes are listed in a **NOTES** dialog from Song Info and by
  `loomtrak info`) and save as XM — quick save never overwrites the original
  `.s3m`/`.it`/`.mod`/`.sid`; SID import preserves exact captured
  pitch/PWM/ADSR/waveform automation for authentic pitch bends/arpeggios and
  mid-note timbre changes; the song-title dialog adds **IMPORT SID...**
  (`D`) for browsing `.sid` files directly; save XM 1.04; export 4-channel
  ProTracker MOD; **MIDI export** (SMF type 1: Song, current Pattern or
  selected Pattern block, plus Current Channel Only); import WAV/MP3/FLAC audio
  samples; export 16-bit stereo WAV in the background with a progress dialog,
  safe Cancel, atomic temp-file rename and the live master/channel/mute/solo
  mix. **Mix Analysis** (`ANALYZE` on Orders or `Ctrl+Shift+A`) renders offline
  through the live mixer/limiter and reports loudness/LUFS, true peak, stereo,
  spectrum, masking, clipping/limiter events, stem-vs-master comparison,
  arrangement energy and actionable feedback across six tabs.
  Built-in file browser (save/export dialogs include **Load Song** / `F9` to
  switch to Open mode in place; `Ctrl+L` or clicking the DIR line types a path,
  and `B` toggles a bookmark for the current folder with clickable bookmarks
  shown in the right-hand panel), overwrite
  confirmation, unsaved-changes prompt and editable Song Info
  (`I` — title, author/tracker, format, counts, engine, arranger overrides and
  estimated length).
- **Built-in demo & learning** — the procedurally synthesized eight-channel
  *Neon Circuit* demo (all eight lanes populated in the startup view), the
  10-lesson in-app tutorial, the written [User Guide](docs/USER_GUIDE.md),
  this README and the complete [Reference](docs/REFERENCE.md).
- **CLI** — render modules to WAV, export MOD, print module info, write the
  demo song, and render UI screenshots headlessly for documentation and testing.
- **App icon & desktop entry** — a custom pixel-art icon embedded into the X11
  window (and packaged as PNG/SVG/ICO with a `.desktop` launcher for Wayland
  and menus).

---

## Screenshots

| | |
|---|---|
| ![Pattern editor](assets/screenshots/pattern.png) | ![Song Arranger](assets/screenshots/arranger.png) |
| Pattern editor with centered playback follow, beat/bar row bands, channel scrollbar and VU meters | Song Arranger: per-channel pattern lane matrix |
| ![FX Assist](assets/screenshots/fx-assist.png) | ![Live Jam](assets/screenshots/jam.png) |
| FX Assist: effect picker, sliders, chips and presets | Live Jam clip launcher with scale lock |
| ![Instrument editor](assets/screenshots/instrument.png) | ![Sample editor](assets/screenshots/sample.png) |
| Instrument editor: instrument bar, envelope/map tabs, 16-layer rack and adaptive inspector | Sample editor: waveform, loop/stereo tools, Record/Render, Trim/Slice |
| ![Guided tutorial](assets/screenshots/tutorial.png) | ![WAV export progress](assets/screenshots/wav-export.png) |
| LoomTrak Academy interactive tutorial | Background WAV export with progress and Cancel |
| ![Sound Lab](assets/screenshots/soundlab.png) | ![Contextual help](assets/screenshots/context-help.png) |
| Sound Lab rotary-knob faceplate (Synth, Drum, FX, SID & Loom3) | Contextual F1 help: clickable map/legend pins, detail pages and shortcuts |
| ![Manual / key reference](assets/screenshots/help.png) | ![Orders and song settings](assets/screenshots/orders.png) |
| In-overlay MANUAL: complete key reference (opened via `? F1` → `MANUAL`) | Orders, song settings, dual engine and export |
| ![Audio Monitor & Limiter](assets/screenshots/audio-monitor.png) | ![Song Info](assets/screenshots/song-info.png) |
| Audio Monitor & Limiter: DSP load, held peak, limiter ceiling and counters | Song Info: format, engine, counts and estimated length |
| ![Visualizer](assets/screenshots/visualizer.png) | ![Lane Source picker](assets/screenshots/lane-picker.png) |
| Visualizer: channel scopes, 40-band spectrum and stereo vectorscope | Song Arranger lane source picker |
| ![Songs in Folder](assets/screenshots/song-list.png) | ![Import Notes](assets/screenshots/import-notes.png) |
| Song/folder dialog: open, import SID, new, save, save as, project, export + folder picker | Import Notes: S3M/IT/SID conversion notes opened from Song Info |
| ![Channel and instrument groups](assets/screenshots/groups.png) | ![Add Instrument chooser](assets/screenshots/add-instrument.png) |
| Channel groups with coloured spanning banners, grouping meters and sidebar instrument groups | Add Instrument chooser: Sound Lab, blank, audio import, Starter Kit, LOOM3 presets or drum kits |
| ![GRID setup](assets/screenshots/grid-setup.png) | ![GRID editor](assets/screenshots/grid-editor.png) |
| GRID setup: record-audio & slice-to-GRID cards, target channels, existing grids, groups, **LOOM3 ACID** preset panel, drum & SID kits | GRID editor: steps, `PLAY` page toggle, Loom3 `ACC`/`SLD` indicators, paint & FX Assist |
| ![LOOM3 ACID sequencer](assets/screenshots/loom3-acid.png) | ![Pattern GRID badges](assets/screenshots/pattern-grid-badges.png) |
| **LOOM3 ACID** — 16-step melody sequencer, live knobs, `-1`/`+1`/`-O`/`+O`, `PLAY L3` & CUT/RES locks | Pattern GRID badges — clickable `L3` (orange) and `GR` (cyan) jump straight to `F4 GRID` |
| ![Master FX Rack](assets/screenshots/master-fx.png) | ![Audio Monitor & Limiter](assets/screenshots/audio-monitor.png) |
| **Master FX Rack** — rotary-knob Drive/Crush, Ping-Pong Delay & Stereo Reverb (6 presets, `MFX1`) | Audio Monitor & Limiter: DSP load, held peak, limiter ceiling and counters (`MIXS`) |
| ![Routing & automation](assets/screenshots/routing.png) | ![Mix Analysis report](assets/screenshots/mix-analysis.png) |
| **Routing & Automation** — channel sends, low-pass filter, sidechain ducking, shared send buses, song-row envelopes and 8 macros (`MIXR`) | **Mix Analysis** — loudness, spectrum, masking, clipping, stems & arrangement feedback |

**Nine built-in colour themes** — top row: Classic VGA, Green Phosphor, Amber
Phosphor; middle row: Cobalt, Royal Blue, Graphite Orange; bottom row: Steel
Teal, Lagoon, **High Contrast** (`--theme high-contrast`, colorblind-safe):

![LoomTrak colour theme presets](assets/screenshots/themes.png)

More screens are in [`assets/screenshots/`](assets/screenshots) (file dialogs
and more).

---

## Community builds

LoomTrak is MIT-licensed and welcomes forks and ports. One community fork by
[ShAIWhisperer](https://github.com/ShAIWhisperer/loomtrak) takes it in a
different direction while upstream LoomTrak stays a deliberately simple
desktop tracker:

- **WebAssembly browser player** — try LoomTrak in your browser at
  [shaiwhisperer.github.io/loomtrak/play/](https://shaiwhisperer.github.io/loomtrak/play/)
- **CRT display mode** — scanlines, curvature, glow and phosphor trails
- **Master FX rack and chip synth instruments** — experimental branches in the fork

The fork's **Visualizer**, **S3M/IT import loaders** and the five **GRID
default drum kits / procedural drum synthesis** were adapted into upstream
LoomTrak with credit (see [Community credits](#license-terms-and-third-party-software)).

---

## Documentation

| Document | What it covers |
|---|---|
| [Documentation website](https://franticnick.github.io/loomtrak/) | Searchable GitHub Pages site built with MkDocs Material: home, User Guide, MIDI & Launchkey, Reference, Help & Tutorial, Building & CLI, Project & License. |
| [Quick start](#quick-start) | Install prerequisites, build in two commands, first 60 seconds in the app. |
| [User Guide](docs/USER_GUIDE.md) | Friendly walkthrough from first launch to arranging, jamming and exporting, with workflow recipes and a key-reference table. |
| [MIDI & Launchkey Mini MK3](docs/MIDI_AND_LAUNCHKEY.md) | Exhaustive MIDI keyboard + Launchkey integration guide: every message, preview/step/live-record rule, sustain, pads, LED colors, knobs, Shift modifiers and troubleshooting. |
| [AI & MCP](docs/AI_AND_MCP.md) | In-app **AI Assist** (`AI` / `Ctrl+Shift+I`), the 84-tool **MCP server** (live GUI and headless), `create_starter` song templates, scale/roman harmony helpers (`get_scale`, `write_progression`), deterministic melody/bass/arp/chord/motif generators, atomic `write_track` with degrees/roman chords/lengths/auto-OFF, `analyze_composition`/`critique_melody` feedback, mixed-layer sound design (`add_layer`/`edit_layer`/`apply_motion_recipe`/`analyze_timbre`), role-tagged presets, drum/SID kit `create_sid_kit`/`create_grid_from_sid_presets` and `get_grid`/`generate_drums`, deterministic mix/masking/stem/arrangement analysis, groove/arrangement/batch transforms, MIDI export, routing/automation tools, the startup Welcome dialog and the update checker. |
| [Reference](docs/REFERENCE.md) | Complete controls, 40 effects (38 XM + SID automation), MOD support/export details, CLI options, test coverage and scope/known differences. |
| [Help & Tutorial](docs/HELP_AND_TUTORIAL.md) | How `F1` / dialog `?` contextual help works, the in-overlay `MANUAL` reference view, and all 10 LoomTrak Academy lessons. |
| [Building & CLI](docs/BUILDING_AND_CLI.md) | Platform requirements, build/run, GUI options, every CLI command, testing, release packaging and docs-site publishing. |
| [Project & License](docs/PROJECT_AND_LICENSE.md) | MIT license, Terms of Use, dependency inventory, credits and contributing links. |
| **In-app help & tutorial** | Press **`F1`** (or click **`?`** in any dialog) for the visual contextual overlay — click pins or guide rows for deeper detail pages, or **`MANUAL`** for the full key reference; **`Ctrl+T`** for the 10-lesson **LoomTrak Academy**. |
| [Terms of Use](TERMS_OF_USE.md) | No-warranty / limitation-of-liability terms and user responsibilities. |
| [Third-party notices](THIRD_PARTY.md) | Full dependency inventory (all 169 lockfile packages + the 46 in the Linux build), licenses, system libraries and references. |
| [License texts](THIRD_PARTY_LICENSES.md) | Verbatim license/notice files from the pinned third-party crates. |

> **Documentation website:** [franticnick.github.io/loomtrak](https://franticnick.github.io/loomtrak/)
> is built with MkDocs Material from the Markdown sources in `docs/` and deployed
> by `.github/workflows/docs.yml`. For first-time publishing, open
> **Settings → Pages → Build and deployment** and set **Source** to
> **GitHub Actions**, then push to `main` or run **Actions → Docs → Run workflow**.
> Local preview: `pip install -r docs/requirements.txt && mkdocs serve`.

---

## Building from source

### Requirements

- **Rust 1.85+** with Cargo (`edition = "2021"`), built with stable Rust
  during development.
- **Linux:** a C compiler, `pkg-config`, ALSA development files
  (`libasound2-dev` on Debian/Ubuntu, `alsa-lib-devel` on Fedora/Arch
  `alsa-lib`) and a working X11 or Wayland session. `cpal` uses ALSA for audio output and capture;
  `minifb` loads X11/Wayland libraries dynamically at runtime.
- **Raspberry Pi / ARM64:** 64-bit Raspberry Pi OS (Pi 4/5 recommended) works
  with the same prerequisites; install Rust via `rustup` (the distro package may
  be older than MSRV 1.85). ARM64 defaults to the 960×540 window (`--scale 1`);
  pass `--scale 2` for FullHD. Release packages include `linux-aarch64` `.deb`
  and `.tar.gz`.
- **macOS / Windows:** CPAL and minifb support both platforms, but this project
  has only been built and tested on Linux so far. On Windows the icon is
  provided as [`assets/icons/loomtrak.ico`](assets/icons/loomtrak.ico) for
  packaging into an `.exe` resource.

### Build commands

```bash
cargo build --release          # optimized binary at target/release/loomtrak
cargo run --release            # build and launch immediately
cargo test                     # 594 tests: 366 unit + 228 UI integration
```

Release builds use thin LTO, one codegen unit, symbol stripping and
`panic = "abort"` (see `Cargo.toml`).

### Application icon and desktop launcher

The icon is a 32×32 pixel-art tile (plus a hand-tuned 16×16 version) defined as
text grids in [`assets/icons/`](assets/icons): a cyan beveled **L**, a yellow
waveform, a magenta playhead and three pattern-note cells. The same grids are
decoded at runtime for the window icon and rendered into
`loomtrak-{16,32,48,64,128,256,512}.png`, `loomtrak.svg`, and a multi-resolution
Windows `loomtrak.ico`.

- **X11:** LoomTrak sets `_NET_WM_ICON` automatically from both embedded sizes.
- **Wayland:** clients cannot set a runtime icon, so compositors use the
  installed `.desktop` entry and icon theme; LoomTrak sets its Wayland app_id to
  `loomtrak` to match.

To add LoomTrak to your application menu, dock and file associations:

```bash
install -Dm755 target/release/loomtrak ~/.local/bin/loomtrak
install -Dm644 assets/loomtrak.desktop ~/.local/share/applications/loomtrak.desktop
for s in 16 32 48 64 128 256 512; do
  install -Dm644 "assets/icons/loomtrak-$s.png" \
    "$HOME/.local/share/icons/hicolor/${s}x${s}/apps/loomtrak.png"
done
install -Dm644 assets/icons/loomtrak.svg ~/.local/share/icons/hicolor/scalable/apps/loomtrak.svg
```

Packagers can copy the same files from `assets/` (`loomtrak.ico` for Windows);
PNG/ICO/SVG files are generated from the canonical `.txt` grids.

---

## Command line

```text
loomtrak [OPTIONS] [FILE.xm|FILE.mod|FILE.s3m|FILE.it|FILE.sid|FILE.loomtrak]
                                             Open the tracker GUI (optionally with a module/project)
loomtrak render <FILE> [-o OUT.wav] [--rate HZ] [--duration SECS]
                                             Render a module to 16-bit stereo WAV
loomtrak info <FILE>                         Print module, pattern and instrument details
                                             (plus S3M/IT/SID import notes)
loomtrak export-mod <FILE> [-o OUT.mod]      Export a module as 4-channel ProTracker MOD
loomtrak demo [OUT.xm]                       Write the built-in "Neon Circuit" as XM
loomtrak samplepack [DIR]                    Export Starter Kit WAV samples + starter.xm
loomtrak mcp [--live | --file PATH | --new]  Run stdio MCP server (live GUI or headless)
loomtrak help | --help                       Show help
loomtrak version | --version                 Show version
```

GUI options (mainly for testing and documentation):

```text
--screenshot FILE.ppm    Render one screen to a binary PPM and exit (needs no display)
--screen NAME            pattern | instrument | sample | orders | arranger | grid | jam | help | tutorial | vis
--dialog NAME            open | save | project | export | import | message | confirm | prompt | fxassist | tools | soundlab | lanepicker | info | songlist | audio | audiodevices | record | render | midi | analysis | masterfx | route | buses | automation | macros | notes | help | welcome | ai | aisettings
--theme NAME             classic-vga | green-phosphor | amber-phosphor | cobalt |
                         royal-blue | graphite-orange | steel-teal | lagoon | high-contrast
--mute-audio             Do not open an audio device
--no-midi                Do not connect MIDI input ports
--scale 1|2              Initial window scale: 1 = 960×540, 2 = 1920×1080
                         (default 2; the window is freely resizable)
```

Quick examples (run from the repository root):

```bash
# Write the demo XM, convert it to MOD, and render both
./target/release/loomtrak demo demo.xm
./target/release/loomtrak export-mod demo.xm -o demo.mod
./target/release/loomtrak render demo.mod -o demo.wav --rate 48000 --duration 60

# Inspect a module
./target/release/loomtrak info assets/demo.xm

# Render any editor screen without opening a window
./target/release/loomtrak --screenshot jam.ppm --screen jam

# Expose the running GUI (or a headless song) to an MCP client
./target/release/loomtrak mcp --live
./target/release/loomtrak mcp --file demos/midnight_acid.loomtrak

# Compatibility check with ffmpeg/libopenmpt (external tool, not bundled)
ffmpeg -i assets/demo.xm -f null -
```

WAV export stops when playback would leave the last song order; for modules
that loop forever via `Bxx` jumps it stops at `--duration` (default 600 s) with
a 5 ms fade. GUI WAV export (`F11`, *Orders → Exp WAV*, or the file browser
Export button) runs in the background with a progress dialog and safe Cancel,
streams to a temporary file and renames it into place on success. See the
[Reference](docs/REFERENCE.md#command-line) for full option details.

---

## Project layout

```text
src/
  model/         Module, Pattern, Cell, Instrument, Sample, Envelope, AcidPatch, mixer state, XM effect IDs
                 (mod.rs + cell.rs, scale.rs, sample.rs, patch.rs, instrument.rs, mixer.rs, module.rs, tests.rs)
  xm.rs          XM 1.04 parser and writer (packed patterns, envelopes, 8/16-bit delta samples)
  modfile.rs     ProTracker-style 31-sample MOD loader and 4-channel MOD exporter
  s3m.rs         Scream Tracker 3 S3M loader + S3M/IT effect conversion shared with it.rs
  it.rs          Impulse Tracker IT loader (instruments, envelopes, IT2.14/2.15 decompression)
  project.rs     Native .loomtrak v2 container (length-prefixed chunks, SIDR bitmask, STRS stereo PCM, atomic writes)
  wav.rs         RIFF/WAVE reader (PCM 8/16/24/32, float32, mono/stereo kept interleaved), 16-bit writer and streaming writer
  audiofile.rs   Audio import loader: WAV + MP3 (`sori-mp3-dec`) + FLAC (`claxon`) to mono or interleaved stereo samples
  wavexport.rs   Background WAV song export thread with progress, cancellation and safe rename
  engine/        FT2-style tick replayer, wait-free triple-buffer telemetry, O(1) lookahead limiter,
                 cubic mixer, Jam mode (mod.rs, effects.rs, mixer.rs, tables.rs, limiter.rs, vis.rs, telemetry.rs)
  midi.rs        Channel-aware MIDI parsing, port classification, Launchkey DAW setup, CC64 sustain
  demo.rs        Procedural samples and the built-in "Neon Circuit" demo module
  drumsynth.rs   Procedural drum-voice synthesis and five default kits (adapted from ShAIWhisperer's fork, MIT)
  grid/          GRID domain model: setup, channels, steps/velocity/notes, rhythm transforms, generators
                 (mod.rs + kit.rs, steps.rs, area.rs, acid.rs, tests.rs)
  starter.rs     Procedural 28-instrument Starter Kit bank (drums, bass, leads, pads/keys, FX)
  synth/         Offline Sound Lab synthesizer & data-table presets (mod.rs, presets.rs)
  sid.rs         Live ChipTune/SID voice model, sidera wrapper, multisample/MOD baking
  sidfile.rs     PSID/RSID parser, compact 6502 player emulator and SID-to-pattern import
  audio.rs       CPAL real-time output stream (all CPAL sample formats, device picker, stream recovery)
  recorder.rs    CPAL audio input capture (device picker, live peaks, mono/stereo take buffer)
  resample.rs    Offline pattern/channel/song bounce into a stereo Sample
  sample_edit.rs Pure silence-trimming and transient-detection helpers
  mix_analysis/  Deterministic offline mix/spectrum/masking/clipping/stem/arrangement analysis + feedback
                 (mod.rs + dsp.rs, feedback.rs, report.rs, tests.rs)
  mix_state.rs   Per-song mixer/limiter state (`MIXS`) synced with the engine
  routing.rs     Per-channel sends/filter/sidechain, send buses, automation lanes, macros and MIDI learn (`MIXR`)
  midi_export.rs Deterministic Standard MIDI File (SMF type 1) writer
  agent_api.rs   AgentSession dispatch/undo/parsers; tests in agent_api/tests.rs
  agent_tools_{compose,compose_analysis,generators,theory,motif,layers,inspect,song,instruments,arrangement,sampling,routing,guide,gen_common}.rs
                 Music-semantic tool handlers (write_track, harmonic/seed generators, layers/timbre, mix analysis, kits, exports)
  agent_tool_schemas.rs + agent_schemas_{core,ext,inspect,music}.rs  MCP/AI JSON schemas (84 tools)
  music_theory.rs Scales, chords, roman numerals and harmony helpers; timbre.rs isolated timbre analysis
  preset_store.rs Per-user Sound Lab custom preset storage (`presets`)
  ai_assist.rs   OpenAI-compatible AI Assist client, tool loop and file-write safeguards
  mcp.rs / mcp_bridge.rs  Stdio MCP server and loopback-token live GUI bridge
  error.rs       Error type
  ui/
    fb.rs          960x540 logical framebuffer, VGA palette, 8x8 bitmap font, primitives
    tutorial.rs    LoomTrak Academy guided-tour lessons and target links
    context_help.rs Contextual F1 / ? help topics, annotated maps and overlay renderer
    fx_assist.rs   Effect catalog, semantic parameter fields, presets and modal geometry
    pattern_tools.rs Pattern Tools definitions (fill/reverse/fade/echo/humanize/groove) and dialog state
    sound_lab.rs   Sound Lab preset/parameter dialog state
    theme.rs       Built-in colour theme presets and palette-remap LUT
    visualizer.rs  VIS screen: channel scopes, FFT spectrum and stereo vectorscope
    icon.rs        Embedded 16px/32px icon grids and X11 _NET_WM_ICON buffer
    layout.rs      Shared pixel geometry, envelope/waveform mapping, Jam grid constants
    app.rs         App state/impl, module wiring and import-note wrapping; types.rs owns Action/Dialog/state enums
    app/           Focused App operations: actions/ (navigation, transport, pattern, grid, instrument,
                   sample_audio, jam, arranger_groups, mixer_routing, dialogs), editing.rs, files.rs,
                   samples.rs, playback.rs, arranger.rs, groups.rs, instrument_groups.rs, layers.rs,
                   instrument_view.rs, sample_view.rs, slice.rs, grid_ops/ (mod.rs, setup.rs, palette.rs,
                   editing.rs, area.rs, acid.rs), fx_assist_ops.rs, pattern_tools_ops.rs, analysis_ops.rs,
                   record_render.rs, routing_ops.rs, sound_lab_ops.rs, undo.rs
    input/         Keyboard/mouse state machine, keyjazz, selection/drag, Jam keys, dialogs
                   (mod.rs, mouse.rs + mouse/{dialogs,mixer,scroll}.rs,
                    global_keys.rs + global_keys/{menus,shortcuts}.rs, dialog_keys.rs,
                    pattern_keys.rs, screen_keys.rs, instrument_mouse.rs, pattern_mouse.rs,
                    grid_mouse.rs, midi_preview.rs); modifiers.rs handles X11 physical key state
    context_help/  Contextual F1 help topics (mod + topics/{editors,screens,panels,audio,overlays}.rs)
    render/        Screen drawing and hotspots: mod.rs, top.rs, pattern/ (mod + header/rows/controls),
                   instrument/ (mod + top/left/layers/inspector), sidebar.rs + sidebar/, sample.rs,
                   orders.rs, arranger.rs, grid.rs, jam.rs, help.rs, dialogs/{mod,info,analysis,
                   record_render,routing,sound_lab,grid_acid_preset,grid_select,slice,fx_assist_modal,file_browser,basic,...}.rs
    mod.rs         Argument parsing, headless screenshots, lock-free render shadow, resizable minifb loop
tests/
  ui_tests/      228 integration tests split by domain (pattern, grid, instrument, sound_lab, sample, audio_io, midi, playback, files, arranger_groups, mixer_routing, ui_shell, ai, undo) for editing, mouse block selection/header track select/edge auto-scroll, clipboard scopes, pattern tools (incl. Humanize/Groove), MIDI export scopes/file flow, Mix Analysis report tabs/feedback, Routing modal (channels/buses/automation/macros), per-song mixer/limiter project persistence and Master FX MIDI learn, chords and chord-type drop-up menu, Starter Kit, F3 mixed audio/Synth/Drum/FX/SID layers with New type/Record chooser and double-click layer editors, Sample child editor (stereo mid/side tools, auto-trim, transient slicing), Slice dialog audition, selected-slice removal and split-into-layers destination, scrubbable preview playhead with Space play/pause, in-app audio record and render-to-sample dialogs/bounces, Sound Lab context-aware edit flows, recipe `.loomtrak` persistence, read-only audio view, live playback/presets/project/XM/MOD baking, type-filtered scrollable preset browser with click-to-preview matching the right panel height, playback continuity across tab switches, sample-map paint/MAP ALL, Space play/Ctrl+Space EDIT keybindings, pattern-block selection frame/Loop? checkbox/F5 loop-preview with channel filtering, row-number whole-line selection previewing all channels, selection preview, pattern cell click audition with FX and stopped/paused gating, instrument/sample workflow actions, drag/drop WAV/MP3/FLAC audio import with embedded .loomtrak persistence, multi-file drop grouped/separately prompt, audio import-browser decoding and multi-select/grouped instrument import, envelope graph click/drag with shared ticks and right-click point delete, sample-list and sidebar instrument click preview, sidebar instrument +/- add/remove, Shift range + Ctrl cherry-pick multi-select and Del multi-delete, Launchkey mapping/LEDs, edit/record modes, live recording, global undo/redo history and labels, MIDI rescan/pattern WAV actions, transport, mixer volume/master controls, audio monitor/clipping counters/limiter settings, transparent lookahead limiter and smooth full-width play-row tint/follow scroll, alternating channel-lane shading and beat-row background bands, contextual F1/dialog help including clicked-tab targeting, clickable map/legend detail pages, keyboard drill-down/back and dialog TAB HELP origin switching, dialogs, file I/O, Arranger, GRID multi-instrument non-destructive setup/record+slice-to-GRID cards and intent/target-start attach/steps/pages/column extend-detach/instrument picker/default drum kits/CHIPTUNE SID kits/custom SID kit picker/SID palette preview stop/active-grid preview loop/beat Shift-drag selection/copy-cut-paste/click-to-paste/page clipping/velocity levels/note entry/root-note latch/generator dialog/rhythm transforms/duplicate page/sound palette popup hover-preview/OFF tile and drag-undo/note-scale picker with OFF, scale snapping and scale dropdowns/FX badges and FX Assist Apply Next/non-destructive FX preview AUTO-TEST-Space/double-click clear/column-edit state reset, Jam, visualizer scopes/spectrum/deck toggle, S3M/IT/SID import open/save flow, import notes dialog, folder prev/next navigation and song list picker, order double-click jumps, colour theme presets/cycle/top-bar button/remap, channel and instrument group create/select/collapse/rename/double-click-rename/remove/undo and project persistence, golden-pixel and deterministic-audio regression smoke checks, rendering
docs/
  index.md                GitHub Pages home page (MkDocs Material)
  USER_GUIDE.md           Friendly walkthrough, workflow recipes and key reference
  MIDI_AND_LAUNCHKEY.md   Complete MIDI keyboard + Novation Launchkey Mini MK3 guide
  REFERENCE.md            Complete controls, effects, MOD format/export, CLI, testing and scope
  HELP_AND_TUTORIAL.md    F1 / ? contextual help, in-overlay MANUAL and LoomTrak Academy lessons
  BUILDING_AND_CLI.md     Install, build, GUI/CLI options, testing, docs build, release packaging
  PROJECT_AND_LICENSE.md  MIT license, terms, dependency notices, credits and contributing
  requirements.txt        Pinned MkDocs / Material versions for the docs site
  stylesheets/extra.css   Retro VGA documentation theme overrides
  assets/brand/           Logo/favicon copies used by MkDocs theme
mkdocs.yml        GitHub Pages documentation site configuration
assets/
  demo.xm        Generated sample of the built-in demo (regenerate with `loomtrak demo`)
  loomtrak.desktop
  icons/         Pixel grids, PNG sizes, SVG, Windows ICO
  screenshots/   UI screenshots used in the docs
tools/
  mkdocs_hooks.py                  Copies repo assets/screenshots into the built docs site
  update-third-party-licenses.py   Regenerates THIRD_PARTY.md and THIRD_PARTY_LICENSES.md
packaging/
  arch/PKGBUILD          Arch Linux package recipe
  windows/loomtrak.iss   Inno Setup installer script (Windows x64)
.github/workflows/
  ci.yml                 Push/PR test suite (`cargo test --locked`) on Linux, macOS and Windows
  release.yml            Tag-triggered Linux x64 + ARM64 (.deb/tar.gz), AppImage, Arch, macOS and Windows builds
  docs.yml               Builds and deploys the MkDocs Material docs site to GitHub Pages on main
```

---

## Testing

```bash
cargo test          # 594 tests: 366 library unit tests + 228 UI integration tests
cargo test --release
cargo build --release
```

The suite covers XM/MOD/WAV parsing and round-trips, WAV/MP3/FLAC audio decoding (generated fixtures, ID3-tagged FLAC, corrupt-file rejection), S3M/IT/SID import (synthetic S3M and IT fixtures plus PSID 6502 player capture, waveform/filter mapping, live engine rendering and XM/project export;
modules, IT2.14/2.15 decompression known-answer vectors and compressor round
trips, truncated/corrupt-file robustness), pattern loops/delays/
breaks/jumps, envelope and panning/volume behavior, ping-pong playback, pattern
editing and block operations, playback follow, dual-engine toggle, FX Assist
mapping and UI flow including GRID context and non-destructive draft preview,
GRID sound palette/painting, note/scale picker with OFF, scale persistence and
scale dropdowns, Pattern chord-type drop-up menu, double-click clear and column-edit safety, instrument/sample
editing, external audio drag/drop, multi-file drop grouped/separately prompt, import-browser multi-select and grouped instrument imports with `.loomtrak` embedding, Live Jam (including its scale dropdown),
Arranger lanes and `.loomtrak` projects, pause/resume, Song Info, guided tutorial, contextual help
topics/maps/dialog `?` navigation with clicked-tab targeting, clickable
pin/legend detail pages, keyboard drill-down/back and dialog TAB HELP origin
switching, visualizer FFT/scopes/spectrum, colour
theme presets/parsing/cycle/top-bar dropdown/palette remap, channel group
create/collapse/rename/ungroup/project persistence, folder prev/next
navigation, interactive
scrollbars, background WAV export progress/cancel, aspect-fit mouse mapping for
resized windows, every screen/dialog render, and application-icon decoding.

Detailed compatibility cross-checks performed during development (libopenmpt /
ffmpeg decode checks, ProTracker MOD comparisons against libxmp test modules,
and live X11 GUI verification) are recorded in
[`docs/REFERENCE.md`](docs/REFERENCE.md#testing-and-verification).

If you change dependencies, regenerate the third-party notices (requires Python
3 with the crate sources extracted by Cargo):

```bash
python3 tools/update-third-party-licenses.py
```

---

## Compatibility and scope

LoomTrak is a from-scratch tracker, not a cycle-exact reproduction of the 1990s
binaries. It loads and saves XM, loads/exports classic 31-sample ProTracker
MODs, opens S3M and IT modules by converting them to the XM engine (Adlib/OPL
instruments, IT new-note actions, filters and pitch envelopes are not
supported), imports C64 PSID files by emulating their 6502 player and
translating captured SID voices into patterns (RSID files that need C64 ROMs
are not supported), and stores native `.loomtrak` projects with arranger-lane
data. It does
not implement 15-sample Soundtracker MODs, Startrekker FLT8 split patterns,
ADPCM/OXM compressed XM samples, or XI instruments. Stereo samples are kept
losslessly in `.loomtrak`; XM and MOD exports downmix them to mono. MOD export
is explicitly loss-aware and prints a conversion report. See
[Scope and known differences](docs/REFERENCE.md#scope-and-known-differences-from-the-original-trackers)
for the full list of limits and design choices.

---

## Contributing

Issues, bug reports and pull requests are welcome on
[GitHub](https://github.com/franticnick/loomtrak). Before submitting a change:

1. Keep the retro, dependency-light design; avoid new heavyweight or copyleft
   dependencies. All Rust dependencies must remain permissively licensed
   (MIT/Apache-2.0-compatible); run `python3 tools/update-third-party-licenses.py`
   if dependencies change.
2. Run `cargo fmt --check`, `cargo test` and `cargo build --release`.
3. Update docs/screenshots when behavior or controls change.
4. By contributing, you agree your contribution is licensed under the
   project's MIT License.

---

## License, terms and third-party software

- **License:** LoomTrak is released under the **MIT License** — see
  [`LICENSE`](LICENSE). `Cargo.toml` declares `license = "MIT"`.
- **Terms of Use:** see [`TERMS_OF_USE.md`](TERMS_OF_USE.md). LoomTrak is
  provided **“as is”, without warranties of any kind**; you use it at your own
  risk and are responsible for backing up your work, safe listening volume,
  and having the rights to any music/samples you load or distribute. To the
  fullest extent permitted by law, the authors, contributors and distributors
  are **not liable for any loss, damage or other liability** connected with
  the software.
- **Third-party software:** direct dependencies are `claxon` (Apache-2.0),
  `cpal` (Apache-2.0), `font8x8` (MIT), `libc` (MIT OR Apache-2.0), `midir`
  (MIT), `minifb` (MIT OR Apache-2.0), `sori-mp3-dec` (MIT OR Apache-2.0),
  `sidera` (MIT, clean-room MOS 6581/8580 SID core), `raw-window-handle`
  (MIT OR Apache-2.0 OR Zlib), `x11-dl` (MIT) and `winapi`
  (MIT/Apache-2.0). All 169 third-party packages pinned in `Cargo.lock` use
  permissive licenses; the Linux build compiles 46 of them. Full inventory,
  system-library notes and behavioral references are in
  [`THIRD_PARTY.md`](THIRD_PARTY.md); verbatim license and notice texts are in
  [`THIRD_PARTY_LICENSES.md`](THIRD_PARTY_LICENSES.md). No GPL/LGPL/AGPL code is
  required or copied by this repository's build.
- **Community credits:** the **Visualizer** (VIS tab: channel scopes, 40-band
  FFT spectrum, stereo vectorscope and deck SCOPE toggle), the **S3M/IT import
  loaders**, and the **GRID default drum kits / procedural drum synthesis**
  (`src/drumsynth.rs`: BOOM, PUNCH, LO-FI, ELECTRO, CRUNCH) were adapted from
  [ShAIWhisperer's LoomTrak fork](https://github.com/ShAIWhisperer/loomtrak)
  (MIT) — thank you!
- **Name & independence:** LoomTrak is an independent project and is not
  affiliated with or endorsed by the authors or rights holders of FastTracker
  II or ProTracker. “FastTracker”, “FastTracker II” and “ProTracker” are used
  only to describe file-format and workflow compatibility. The name “LoomTrak”
  was chosen after checking web/trademark searches, package registries and
  domain/DNS availability.

<p align="center"><sub>Built with Rust · XM + MOD · dual-engine retro tracker</sub></p>
