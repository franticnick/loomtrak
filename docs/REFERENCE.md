# LoomTrak Reference

Complete keybindings, effect coverage, command-line options, file-format
details, test coverage and known differences from the original trackers.

- New here? Start with the [docs home](index.md) and [Quick start](BUILDING_AND_CLI.md#quick-start).
- Prefer a guided walkthrough? Read the [User Guide](USER_GUIDE.md) or press
  **`Ctrl+T`** inside the app for the 10-lesson **LoomTrak Academy** tutorial.
- Press **`F1`** (or **`?`** in any dialog) for the visual contextual help overlay; click **`MANUAL`** inside `F1` for the full key reference.
- Using a MIDI keyboard or Launchkey Mini MK3? The dedicated
  [MIDI & Launchkey guide](MIDI_AND_LAUNCHKEY.md) explains every message,
  pad layout, LED color, knob mapping and troubleshooting step.

## Contents

1. [Command line](#command-line) — GUI flags, examples and WAV export behavior
2. [Controls](#controls) — global keys, contextual help, MIDI keyboard, tutorial, Song Info, dual engine,
   pattern editing, FX Assist, instruments/samples, GRID, Orders, Routing &
   Automation, Master FX, Song Arranger and Live Jam
3. [Supported effects](#supported-effects) — 38 XM effect entries + SID automation
4. [ProTracker MOD support](#protracker-mod-support) — loading, playback and
   [4-channel MOD export](#protracker-mod-export)
5. [S3M and IT import](#s3m-and-it-import) — Scream Tracker 3 / Impulse
   Tracker loading, effect conversion and what is approximated
6. [SID (PSID) import](#sid-psid-import) — C64 SID player emulation,
   voices-to-pattern conversion and export behavior
7. [Testing and verification](#testing-and-verification) — test coverage and
   compatibility cross-checks
8. [Scope and known differences from the original trackers](#scope-and-known-differences-from-the-original-trackers)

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
loomtrak help | --help                       Show help
loomtrak version | --version                 Show version
```

GUI options (mainly for testing and documentation):

```text
--screenshot FILE.ppm    Render one screen to a binary PPM and exit (needs no display)
--screen NAME            pattern | instrument | sample | orders | arranger | grid | jam | help | tutorial | vis
--dialog NAME            open | save | project | export | import | message | confirm | prompt | fxassist | tools | soundlab | lanepicker | info | songlist | audio | audiodevices | record | render | midi | analysis | masterfx | route | buses | automation | macros | notes | help
--theme NAME             classic-vga | green-phosphor | amber-phosphor | cobalt |
                         royal-blue | graphite-orange | steel-teal | lagoon | high-contrast
--mute-audio             Do not open an audio device
--no-midi                Do not connect MIDI input ports
--scale 1|2              Initial window scale: 1 = 960×540, 2 = 1920×1080
                         (default 2; default 1 on Linux ARM64; freely resizable)
--integer-scale          Snap framebuffer scaling to whole integers with themed borders
--reduced-motion         Disable title marquee and smooth decorative motion
```

Examples:

```bash
# Write the demo XM, convert it to MOD, and render both
./target/release/loomtrak demo demo.xm
./target/release/loomtrak export-mod demo.xm -o demo.mod
./target/release/loomtrak render demo.mod -o demo.wav --rate 48000 --duration 60

# Inspect a module
./target/release/loomtrak info assets/demo.xm

# Render any editor screen without opening a window
./target/release/loomtrak --screenshot jam.ppm --screen jam

# Compatibility check with ffmpeg/libopenmpt
ffmpeg -i assets/demo.xm -f null -
```

WAV export stops when playback would leave the last song order; for modules
that loop forever via `Bxx` jumps it stops at `--duration` (default 600 s).
The last 5 ms are faded to avoid end clicks.

GUI WAV export (`F11`, *Orders → Exp WAV*, or the file browser Export button)
captures the current mixer and limiter state (master volume, per-channel
faders, pan/width, mute, solo, limiter ON/OFF and ceiling) so the mixdown
matches live playback. CLI `render` uses the mixer/limiter stored on a
`.loomtrak` song (`MIXS`) and neutral defaults for other formats. Top-bar **`PAT WAV`** (or
`Ctrl+Shift+W`) is a separate export mode that renders only the currently
selected pattern/order slot **once** (suggested filename `<song>_Pxx.wav`),
ignoring other orders and arranger lane overrides; it uses the same background
progress dialog, mixer snapshot and safe cancel. It runs on a background thread and
shows a retro **EXPORTING WAV** dialog with a segmented progress bar, rendered
seconds vs. estimated song length, an extended-render indicator for looping
songs, and a **CANCEL EXPORT** button (`Esc` also cancels). The interface stays
responsive while rendering. The exporter streams 16-bit PCM into a hidden
temporary file and renames it into place on success, so cancelling or an error
never deletes an existing output file and leaves no partial `.part` file
behind.

![WAV export progress dialog](../assets/screenshots/wav-export.png)

MOD export prints conversion notes to stderr (CLI) or shows a summary dialog
(GUI); see [ProTracker MOD export](#protracker-mod-export).

## Controls

Press **F1** inside the app for the visual contextual help overlay on the current screen or dialog; click **MANUAL** inside `F1` to open the full cheat sheet without leaving your editor. Every dialog header also has a **`?`** button.

### Global

| Key | Action |
|---|---|
| `F1` | Toggle contextual visual help for the current screen or dialog (top-bar `? F1` and dialog `?` buttons do the same) |
| `F2` / `F3` / `F4` / `F12` | Pattern editor / Instrument editor (Layers) / GRID step sequencer / Orders & song settings |
| `Ctrl+J` or the `JAM` tab | Live Jam clip launcher |
| `Ctrl+K` or the `VIS` tab | Visualizer: per-channel scopes (click = mute), 40-band spectrum analyzer, stereo vectorscope/correlation; click the deck `SCOPE` box to flip it to a mini spectrum |
| `Space` / `Shift+Space` / `F5` / `F6` / `F7` / `F8` | `Space` toggles play/pause in place on Pattern/Arranger/Visualizer (starts song or armed selection loop when stopped; pauses/resumes when playing); `Shift+Space` restarts from the beginning (current pattern row 0, armed selection loop from its first row, or GRID page preview from its first step) / Play song / Play pattern / Play from cursor order+row / Stop |
| `P` or `Pause`, or top-bar `PAUSE`/`RESUME` | Pause / resume playback in place (position, row, tick, envelopes and sample offsets freeze; audio goes silent until resumed) |
| `I` | Open **Song Info**: name, author/tracker, format, source path/size, engine, channels, speed/BPM, patterns/orders, instruments/samples, arranger overrides and estimated length, with **Rename Name** and **Edit Author** buttons |
| Click the song title in the top bar | Open the **Song / Songs in Folder** dialog (also for unsaved songs): **OPEN...** (`O`), **IMPORT SID...** (`D`, `.sid` file browser), **NEW SONG** (`N`), **SAVE** (`S`), **SAVE AS XM** (`A`), **SAVE PROJECT** (`P`), **EXPORT WAV** (`W`), **EXPORT MOD** (`M`), **PAT WAV** (`T`), plus the sorted folder song list (`.xm`, `.mod`, `.s3m`, `.it`, `.sid`, `.loomtrak`; click a row or press Enter to load; unsaved songs still list the last folder; same auto-play/unsaved rules); **INFO**/`I` opens Song Info |
| `Shift+F8` | Panic / All Notes Off (silences all playing voices and previews immediately) |
| `Ctrl+Shift+L` | Toggle integer pixel scaling vs. FIT stretching |
| `Ctrl+Shift+U` | Clone / make the current pattern unique and point the current order at it |
| `Ctrl+Enter` | Jump to the instrument number under the cursor (Pattern and GRID) |
| `Ctrl+Shift+T` | Cycle the colour theme preset; the top-bar **THEME** button before `? F1` opens a dropdown of all nine presets (`Up`/`Down` + `Enter`, `Esc`/outside closes); status bar shows the name |
| `F9` / `F10` / `F11` | Open module / Save module as XM / Export song to WAV; while a Save/Export file dialog is open, `F9` or **Load Song** switches it to Open mode in place |
| `Ctrl+Shift+W` or top-bar `PAT WAV` | Export only the current pattern to WAV once |
| `Ctrl+Shift+R` or top-bar `RESCAN` | Close and reopen all MIDI inputs (re-applies Launchkey DAW setup) |
| `Ctrl+M` | Export as ProTracker MOD |
| `Ctrl+O` / `Ctrl+S` / `Ctrl+N` | Open / Quick save / New module |
| Window close button | With unsaved edits, shows an **Unsaved changes** prompt: **SAVE & CLOSE** (`S`/`Enter`; in-place for native `.xm`/`.loomtrak` paths, otherwise opens the Save dialog and exits after a successful save), **DON'T SAVE** (`D`), or **CANCEL** (`Esc`; restores any prior dialog). Cancelling or failing a save keeps the app open; a clean song exits immediately |
| `Ctrl+I` | Import an audio sample (WAV/MP3/FLAC) into the current instrument |
| `Ctrl+Z` / `Ctrl+Y` / `Ctrl+Shift+Z` | Undo / Redo any module edit (pattern, instrument, sample, arranger, orders, song settings); visible UNDO/REDO buttons live in the sidebar Inspector and Pattern toolbar |
| `Ctrl+F` | Toggle pattern-view follow during playback |
| `Ctrl+PageUp` / `Ctrl+PageDown` | Previous / next supported module or project in the same folder (wraps around; the `<` / `>` buttons just before PLAY in the top bar and the Song Info `< PREV` / `NEXT >` buttons do the same; asks before discarding unsaved changes) |
| Double-click an order (while playing) | Jump playback to it immediately: Song starts that order at row 0, Pattern loop switches to its pattern, Jam launches the slot; single click still selects and pauses follow |
| Click sample cell (F3) / instrument row (sidebar) | Select that sample/instrument and start its audio preview (clicking another switches, clicking the same item restarts; sidebar uses the C-4 mapped sample or first non-empty sample; Shift-click range and Ctrl-click cherry-pick stay silent for multi-selection) |
| `Ctrl+R` | Arm / disarm live recording (`REC`); top-bar/toolbar `REC` buttons also toggle it |
| `Ctrl+H` / `Ctrl+Shift+H` | Toggle chord mode (spread notes across channels) / cycle chord type |
| `Ctrl+P` | Open Pattern Tools (on the Pattern screen) |
| `Ctrl+W` | Toggle pattern wrap into the next order/pattern (on the Pattern screen) |
| `Ctrl+G` | Create a channel group from the selected channel block (or cursor channel) on Pattern; on Instrument (or with a sidebar instrument range) create an instrument group |
| `Ctrl+Shift+G` | Collapse/expand the selected/current channel or instrument group (also click a group header arrow, or `Enter` when a channel group header is selected; `Enter`/`Space` on an Instrument group header) |
| `Shift+click` instrument row | Extend the sidebar instrument selection range from the current anchor (for instrument grouping or multi-delete) |
| `Ctrl+click` instrument row | Toggle that row in a cherry-picked multi-selection; highlighted rows delete together with `Del` |
| `Del` / `-` on selected instruments | With the INSTRUMENTS list focused (any screen, including Grid), on F3 with no env point selected, or via the sidebar `-` button: remove all selected non-empty instruments after one confirmation (one undo step; pattern notes keep instrument numbers). With an instrument-group header selected, `Del` (list focus) and `-` ungroup it instead (immediate, undoable; instruments keep their slots) |
| `Ctrl+T` | Open the Guided Tutorial (LoomTrak Academy); remembers the last lesson |
| `Ctrl+Shift+M` or the `ARRANGER` tab | Open the Song Arranger / channel-lane matrix |
| `Ctrl+Shift+A` | Open **Mix Analysis** (mix/spectrum/masking/clipping/stems/arrangement report) |
| `Ctrl+Shift+E` | Open the **Master FX Rack** |
| `F4`, `Ctrl+Shift+B`, or the `F4 GRID` tab | Open the GRID step sequencer |
| `Ctrl+Shift+S` | Save a native `.loomtrak` project (keeps arranger lanes, channel/instrument groups and GRID) |
| `Ctrl+Up` / `Ctrl+Down` | Previous / next instrument (previous / next slot on Orders & Arranger screens) |
| `Esc` | Close dialog / cancel numeric edit / clear selection / stop playback / back to pattern |
| Help overlay `Left`/`Right`/`Up`/`Down`, `PgUp`/`PgDn`, wheel | Overview: previous / next contextual help topic. Detail page: previous / next related entry |
| Help overlay click / `1`–`9` | Open the deeper detail page for a map pin or numbered guide row |
| Help overlay `Esc` / `Backspace` | Detail page: back to the topic overview; overview `Esc`: close help untouched |
| Help overlay `F1` | Close help from anywhere and return to the screen/dialog untouched |
| Help overlay `TAB HELP` | When a dialog supplied the topic: switch to the underlying top tab's help topic without closing the dialog |
| Mouse wheel over sidebar | Instruments list steps selection; mixer pages 10-channel banks |
| Sidebar mixer `VOL`/`PAN`/`WID` buttons | Choose what each row's number and bar edit: volume 0–200%, pan/balance 0–255 (128 = centre), or stereo width 0–200% (100 = normal) |
| Sidebar mixer bar / numeric readout | Drag the active parameter; click the number to reset it (volume 100%, pan 128, width 100%) |
| Sidebar `MSTR` strip | Drag master output 0–200%; `-`/`+` step 5%; click the percentage to reset 100% |
| Sidebar `AUDIO` strip | Smoothed DSP load bar, held/slow-release pre-limiter peak (`-inf`/whole dBFS, 8 Hz refresh), limiter-hit `L` and hard-clip `C` counts; click to open **Audio Monitor & Limiter** |
| Audio Monitor & Limiter dialog | `L` toggle limiter, `Left`/`Right` ceiling preset (-0.2/-1/-3/-6 dBFS), `M` lower MSTR by 5%, `R` reset counters, `Esc`/`Enter`/CLOSE |
| Sample editor Record / Render buttons | Open the Record Audio input-capture dialog / Render to Sample offline-bounce dialog |
| Window edges/corners | Resize freely; 16:9 content scales with aspect-fit letterboxing |

### MIDI keyboard input

LoomTrak connects automatically to **all available MIDI input ports** at
startup (ALSA sequencer on Linux, CoreMIDI on macOS, WinMM on Windows); the
connected port names are printed to stderr and shown in the status bar. Pass
`--no-midi` to disable MIDI input.

- Note-on previews the selected instrument (the Sample child editor, opened by double-clicking an audio layer, previews the selected sample
  directly; `JAM` applies scale lock when enabled). Volume/panning envelopes and
  auto-vibrato are applied to MIDI previews too.
- With `F2` Pattern, EDIT on, the cursor in the note column, and playback
  stopped/paused, incoming MIDI notes are step-written at the cursor using the
  selected instrument and advance by the edit step. During playback, EDIT
  without REC only auditions; REC records live at the playhead. Notes outside
  the XM range (C-0..B-7) are ignored.
- With `REC` armed (`Ctrl+R` / top-bar `REC`) while playback runs on `F2`
  Pattern, MIDI and computer-keyboard notes are **live-recorded** at the
  playing pattern/row on the selected channel (row-quantized, regardless of
  cursor column); key release writes `OFF` at the release row if later and
  still empty. Stopping playback clears held-note state.
- The sustain pedal (CC64) holds notes after key release (and delays live
  note-offs until pedal-up); CC120/CC123 clear sounding notes. Velocity,
  aftertouch, pitch bend and MIDI clock are not interpreted (velocity 0 note-on
  is treated as note-off).
- Computer-keyboard piano keys and MIDI notes share the monophonic preview; a
  MIDI note-off/release falls back to the most recent held MIDI key, if any.
- All MIDI input ports are opened at startup; top-bar **`RESCAN`** (or
  `Ctrl+Shift+R`) closes and reopens them on demand for devices plugged in
  later, re-applying Launchkey DAW mode. Use `--no-midi` to disable MIDI.

### Novation Launchkey Mini

Ports whose names contain `Launchkey` are classified as the performing port
(keys, Drum/Custom pads, custom knobs) or the DAW port (`DAW`, `MIDI 2`, `#2`,
`MIDIIN2`). When a Launchkey is present at startup LoomTrak opens its DAW output
port, sends DAW-mode enable (`9F 0C 7F`), selects the Session pad layout
(`BF 03 02`) and Pan pot mode (`BF 09 03`), and appends `Launchkey ready` to the
status bar. On exit it sends DAW-mode off (`9F 0C 00`).

Transport and control buttons:

| Input | Action |
|---|---|
| Ch16 CC 115 (Play, press) | If stopped: play from cursor order/row (`Shift` = loop pattern). If playing: pause resume when paused, otherwise stop. |
| Ch16 CC 117 (Record, press) | Toggle live recording; when stopped the first press also starts a pattern loop. |
| Ch16 CC 104 (`>` Scene Launch) | Play/loop current pattern; on `JAM` launches the selected clip. |
| Ch16 CC 105 (Stop/Solo/Mute) | Cycle bottom-pad mode `CLIPS` → `STOP` → `SOLO` → `MUTE` → `CLIPS`. |
| CC 108 (Shift) | Tracks Shift state for Play, track navigation, Master volume (knob 4) and selected-channel mixer fader (knob 7). |
| CC 103 / CC 102 (Left/Right; Shift+Arp / Shift+Fixed Chord) | Previous / next channel when Shift is held. |
| Ch16 CC 116 / 118 | Optional Stop / Play-pattern fallbacks (full-size Launchkey transport). |
| MIDI Real-time `0xFA`/`0xFB`/`0xFC` | Start / continue-resume / stop (standalone Play button firmware 1.2+). |
| Ch16 CC 3 (pad layout report) | Tracked: 1 Drum, 2 Session, 5–8 Custom, 9 Device Select, 10 Navigation. |
| Ch16 CC 9 (pot mode report) | Consumed. |

Launchkey's built-in **Arp**, **Fixed Chord**, **Transpose** and **Octave**
controls work in the keyboard hardware and send ordinary MIDI notes/CCs into
LoomTrak, so preview, step entry and live recording capture their output
without extra mapping.

Pads:

- **Drum layout (CC3 = 1):** pads send notes 36–51 on channel 10 and are
  handled like any MIDI note (preview / step / live record).
- **Session layout (default, CC3 = 2):** pads send high notes on channel 1.
  Top-row notes 96–103 toggle mute on channels 1–8. Bottom-row notes 112–119
  perform the current Stop/Solo/Mute mode action on channels 1–8:
  `CLIPS` launches/queues Jam order `jam_page*40 + pad`, `STOP` silences the
  channel immediately, `SOLO` toggles solo, `MUTE` toggles mute.
- Device Select/Navigation pad notes are consumed so they do not play piano
  notes. Custom/Custom-mode pads pass through as normal notes/CCs.

Pad LED feedback (differential updates sent each UI frame, only on change):
Session layout uses static-colour Note On channel 1 LEDs (notes 96–103 top row,
112–119 bottom row). Top row shows mute state (blue unmuted, yellow muted).
Bottom row shows the active Stop/Solo/Mute mode: `CLIPS` (orange selected
order, green playing Jam clip, yellow queued, cyan existing, off missing),
`STOP` (red), `SOLO` (blue soloed, off otherwise), `MUTE` (yellow muted, blue
unmuted). Drum layout uses channel 10 LEDs on pad notes 36–51 with idle color
blue (audition), orange (EDIT), red (REC), turning green while a pad is held.
When the pad layout changes, all 16 LEDs are refreshed for the new layout;
Custom/Custom-mode layouts leave device LEDs unchanged. Launchkey Play/Record/
Shift buttons have no LEDs per Novation's implementation guide.

Knobs (CC 21–28, absolute value 0–127; accepted on the Launchkey ports in both
DAW and custom/user knob modes):

| Knob | Function | Mapping |
|---|---|---|
| 1 | Tempo | 40–240 BPM (`bpm` updated live and in the song header) |
| 2 | Swing | 20–80% row-pair swing; 50% = straight (`40–240`-style center around 64) |
| 3 | Speed | 1–31 ticks/row (live and in the song header) |
| 4 | Global volume (`Shift`: Master volume) | 0–64 global (`Shift`: 0–200% master gain) |
| 5 | Edit step | 0–64 rows |
| 6 | Instrument | 1–128 |
| 7 | Channel (`Shift`: selected channel mixer volume) | 1–module channels (`Shift`: 0–200%) |
| 8 | Order | 1–order count (selects an order) |

Swing timing stretches even rows to `2*s` and shortens odd rows to `2*(1-s)` of
the base tick, preserving average tempo. Swing is a live performance setting
(not stored in XM/MOD); it resets to 50 when a new module is loaded. Master
gain, per-channel faders/pan/width, mute/solo and limiter ON/OFF/ceiling are
stored per song in `.loomtrak` (`MIXS` chunk; 0–200%, 100% = unity); loading a
song applies its stored state, while new songs and files without `MIXS` start
from neutral defaults. Knob movements show their values in the status bar.

### Guided tutorial (`Ctrl+T`) and written guide

Press `Ctrl+T` anywhere (outside text prompts) to open **LoomTrak Academy**, a
10-lesson interactive tour: welcome, transport/pause, pattern entry, blocks,
FX Assist, instruments/samples, Orders/Arranger, Live Jam/mixer, files/
projects/export, and the dual engine. Move with `Left`/`Right` (or
`Enter`/`Space`/`Home`/`End`), press the **OPEN …** button to jump to the
editor a lesson describes, and `Ctrl+T` returns to the same lesson when you
come back. The in-overlay **MANUAL** view and contextual help topics also mention `Ctrl+T`.

For a printable/readable walkthrough with workflow recipes (first edit in 60
seconds, making a variation, arranger layering, FX Assist columns, Live Jam
auditioning, exporting safely, and a full key reference), see
[`docs/USER_GUIDE.md`](USER_GUIDE.md).

![Guided tutorial](../assets/screenshots/tutorial.png)

### Contextual help (`F1`, `?` buttons, in-overlay `MANUAL`)

Press **`F1`** on any main screen, click the top-bar **`? F1`** button, or
press **`F1`** / click the **`?`** button in the top-right of any dialog to open
the visual context help overlay. It stays on top of the current screen/dialog
(dialog state is preserved), dims the background, and shows:

- **SCREEN MAP** — annotated schematic of the current screen/device with
  numbered pins matching the legend; plus a **KEY SHORTCUTS** panel. Every pin
  and numbered guide row is clickable (with a `>` marker).
- **Guide** — a tagline, short summary and numbered plain-language items
  explaining every mapped region, control and shortcut in context.
- **Detail pages** — click a pin/row or press `1`–`9` to open a deeper page
  with **DEEP DIVE** text, **HOW TO USE** steps, a **TIP**, clickable
  **RELATED AREAS** and full shortcuts. `Left`/`Right`/`Up`/`Down`/wheel walk
  related entries; `Esc`/`Backspace` (or **BACK**) returns to the topic map.
  Arranger's **Arranger actions** detail includes the full **To Pat** baking
  explanation (combines primary pattern + overrides/OFF into a new `Pxx`,
  assigns it to the slot and clears the slot's lane overrides).
- **Topic navigation** — `TOPIC nn/mm` in the header; `< PREV` / `NEXT >`,
  arrow/Page keys or mouse wheel cycle the 10 screen topics (Pattern, Instrument,
  Sample, Orders, Arranger, Jam, GRID, Manual, Tutorial, Visualizer) and, when
  opened over a dialog, that dialog's topic. The overlay always records the
  active top tab as its origin (`opened from <tab>` in the header when a
  dialog supplies the topic).
- **Closing** — `F1` closes from map or detail; `Esc` closes from the topic map
  and steps back from detail; `CLOSE [F1]` works from any page. Return state is
  unchanged and MIDI/Launchkey input is ignored while help is open.
- **Footer actions** — over a screen only: **MANUAL** switches the overlay
  to the full cheat sheet without changing your tab or cursor (`Esc`/`BACK`
  returns to the topic map), and **TOUR** opens LoomTrak Academy (`Ctrl+T`).
  Over a dialog, **TAB HELP** switches to the underlying tab's help without
  closing the dialog, and **CLOSE [F1]** returns to the dialog.

Dialog topics cover File (open/save/project/WAV export/MOD/MIDI export/import),
FX Assist, Pattern Tools, Sound Lab, WAV export progress, MIDI export scope
dialog, Mix Analysis report, Lane Source picker, GRID instrument picker, Add
Instrument chooser, Song / Songs in Folder, Song Info, Import Notes, Audio
Monitor & Limiter, Record Audio, Render to Sample, Confirm, Prompt and Message
dialogs. `--dialog help` opens the overlay for the
selected `--screen` in headless screenshots.

### Song info and author metadata

Press `I` to open **Song Info** (clicking the song title in the top bar opens
the **Song / Songs in Folder** dialog instead; its INFO button or `I` opens
Song Info). It
shows the module name, author/tracker field, format (`.xm`, `.mod`, `.s3m`,
`.it`, `.sid`, `.loomtrak` or unsaved), source path and file size, modified state, frequency
engine, channel count, speed/BPM, pattern/order counts, used instruments and
samples, arranger lane overrides and estimated song length. **Rename Name**
edits the 20-character module title; **Edit Author** edits the 20-character
tracker/author string. For converted S3M/IT/SID modules with lossy
conversions a **NOTES (n)** button opens the scrollable **Import Notes** dialog
(also reachable with `--dialog notes`).

When the loaded song has a file path, the **Folder** row shows its position
among the supported modules/projects in the same folder (for example
`song 4 of 12`), and **< PREV** / **NEXT >** step through them. Clicking the
song title in the top bar opens the **Song / Songs in Folder** dialog (new,
save, save-as/project and export actions plus the folder list sorted like the
file browser, `*` marks the loaded song; click a row or press Enter to load
it), while the `<` / `>` buttons just before **PLAY** and
`Ctrl+PageUp` / `Ctrl+PageDown` step through the folder directly; navigation
wraps around, rescans the folder on each step, and asks before
discarding unsaved changes. If the current song is actively playing, the newly
loaded song starts playing too in the same mode (Song from order 0, Pattern
loop, or Jam); if the previous song was paused or stopped, the new one loads
silent.

![Song / Songs in Folder dialog](../assets/screenshots/song-list.png)

XM has no dedicated author field: it stores a 20-character module name and a
20-character tracker string, and many XM authors put their name in the tracker
string. LoomTrak labels that field **Author/Tracker** and writes it back to the
XM header and to `.loomtrak` projects. MOD files only store a 20-character
title, so the loader marks their tracker as `MOD import` (S3M and IT files
are marked `S3M import` / `IT import`; SID files keep the PSID author string
when present); editing it is kept in
memory/projects only and is not written to exported `.mod` files (MOD has no
field for it). From a terminal, `loomtrak info FILE` also prints module
details including tracker, counts, speed/BPM, engine, duration, order list,
instruments and arranger override count.

### Dual-engine badge

The top bar shows `XM-LIN` (cyan) or `PT-AMI` (green) next to the LoomTrak
logo. Clicking it toggles the frequency engine:
- **XM linear** — FT2-style linear period table (`XM-LIN`).
- **ProTracker / Amiga** — classic Amiga period table (`PT-AMI`).

The same toggle is available in *Orders → Engine*. Newly loaded XM files
default to XM linear; loaded MOD files default to ProTracker periods. Switching
applies to subsequently triggered notes and pattern effects.

### Pattern editor

![Pattern editor with channel and instrument groups](../assets/screenshots/groups.png)

| Key | Action |
|---|---|
| `Space` | Toggle play/pause in place (armed selection loop included; GRID page preview on GRID). `Shift+Space` restarts the current pattern (or armed selection loop / GRID page) from the beginning |
| `Ctrl+Space` | Toggle EDIT (step entry; amber border) / JAZZ audition (starts OFF); tool bar `EDIT` button mirrors it |
| `Enter` | Open **FX Assist** for the cursor cell (effect picker + parameter editor) |
| `Ctrl+1`–`Ctrl+9` / `Ctrl+0` | Set edit step 1–9 / 0 rows (0 = stay on row) |
| `Ctrl+-` / `Ctrl+=` | Decrease / increase edit step (0–64) |
| `Ctrl+R` or `REC` button | Arm / disarm live recording during playback |
| `Ctrl+P` or `TOOLS` button | Open Pattern Tools (fill, reverse, fade, echo, log interp, humanize, groove) |
| `Ctrl+W` or `WRAP` button | Toggle pattern wrap into next order/pattern |
| `Ctrl+H` / `Ctrl+Shift+H` | Toggle chord mode / cycle chord type |
| `Insert` | Insert a blank row at the cursor in the current channel (EDIT mode; shifts down) |
| `Shift+Delete` | Delete the cursor row in the current channel (EDIT mode; shifts up) |
| `PAT xx v` header button | Open the pattern picker drop-down listing all patterns with row/event counts and order usage (`Up`/`Down`/`PgUp`/`PgDn`/`Home`/`End` + `Enter`, wheel, click, `Esc` closes). Referenced patterns select an order using them; unreferenced patterns edit directly (`F6` / `PAT WAV` target the chosen pattern; leaving Pattern restores the selected order's pattern). `Space` or `Shift+click` ticks `[x]` marks; `Delete`/`Backspace` or the footer `DELETE N` button removes marked patterns (or the highlighted pattern when none are marked), removing order slots whose primary pattern was deleted and resetting Arranger lane overrides that borrowed a deleted pattern to Primary (one order for the first remaining pattern is kept if all slots go); `+ NEW` appends a fresh pattern + order. New and delete are undoable with `Ctrl+Z` |
| Arrow keys | Move row and cell cursor; Left/Right walks every digit |
| Click a pattern cell (stopped or paused) | Audition that channel's note through the pattern engine with the cell's volume column, effect/parameter, envelopes, auto-vibrato and mixer levels; only that channel is audible, the row is held (no retrigger/advance) and the preview auto-stops after about 1.3s. Missing instrument numbers inherit the channel's last instrument above the row (or the selected sidebar instrument); tone portamento glides from the previous note. Clicking an empty/effect-only cell stops it. While paused, clicking another row (or moving the cursor with arrows / clicking a row number) moves the paused transport to that row, so preview end or Space/PAUSE resumes from that row at tick zero and keeps the paused order/pattern (state is restored with the new row). During active playback a click only selects (never interrupts) |
| Mouse drag in grid | Select a rectangular block (press, drag across rows/channels, release; drag above/below edges to auto-scroll; `Shift+click` extends) |
| Click/drag row numbers (`00x` gutter) | Select whole lines across all channels (single click selects one line; vertical drag selects a row range; click/drag above/below auto-scrolls) |
| `PLAY SEL` / right-click in grid | Loop-preview only the selected rows/channels and auto-tick the selection frame's `Loop?` checkbox (other channels filtered; `F8`/STOP ends playback, `Loop?` stays armed) |
| Selection frame `Loop?` checkbox + `F5` | The selection gets a frame with a `Loop?` checkbox (bottom-right); tick it and `F5` loops the selected rows/channels (cell-block selections filter other channels; whole-line row selections play all channels; `F8`/STOP ends). Unchecking while that loop is sounding stops it immediately; clearing the selection resets the checkbox and stops the loop |
| Selection frame `▼` / `▲` buttons | Transpose every note in the selection down/up: one scale step while `LOCK` is on (notes stay in the selected scale), or ±1 semitone when `LOCK` is off. Shift+click transposes by a full octave (±12), scale-snapped while `LOCK` is on |
| Click channel header (`CHxx`) | Select the whole channel track (all rows); Shift+click still toggles mute. The header shows a red `MUTE` badge on muted channels and a yellow `SOLO` badge on soloed channels instead of the VU meter |
| Click channel-group title (`v NAME` banner / `> NAME` collapsed header) | Select the group; while playing, clicking again exclusively solos (and unmutes) the group. Shift+click toggles mute for every member channel (mutes all, or unmutes all when every member is muted) without selecting or soloing |
| `Shift+Up/Down`, `Shift+PgUp/PgDn`, `Shift+Home/End` | Extend block selection by rows |
| `Shift+Left/Right` | Extend block selection by channel |
| `Tab` / `Shift+Tab` | Next / previous channel |
| Channel scrollbar | Click `<`/`>`, click track to jump, drag thumb, or swipe horizontally over the grid |
| `PgUp` / `PgDn`, `Home` / `End` | Move 16 rows, first/last row |
| `[` / `]` (or `-` / `=`) | Octave down / up (0–7) |
| `Z S X D C V G B H N J M` | Piano keys, lower octave (C … B) |
| `Q 2 W 3 E R 5 T 6 Y 7 U` | Piano keys, upper octave (C … B) |
| `1` or `` ` `` | Note off (writes `OFF`) |
| `Delete` | Clear cell, or the whole selected block |
| Hex digits | Edit instrument (01–80), volume, or effect parameter at the cursor |
| `Ctrl+C` / `Ctrl+X` / `Ctrl+V` | Copy / cut / paste the selected block (or current cell) |
| `Ctrl+Shift+C` / `Ctrl+Shift+X` / `Ctrl+Shift+V` | Copy / cut / paste the whole current track (all rows of the current channel; paste anchors at row 0) |
| `Ctrl+Shift+F` | Cycle copy scope: `ALL` → `NOTE+INS` → `NOTE` |
| `Ctrl+A` | Select the whole pattern |
| `Ctrl+E` | Interpolate set-volume and same-effect parameters across a multi-row selection |
| `Ctrl+Shift+Up/Down` | Transpose selected notes (or whole pattern) ±1 semitone, or ±1 scale step while `LOCK` is on |
| `Ctrl+Shift+PgUp/PgDn` | Transpose selected notes (or whole pattern) ±12 semitones |

**EDIT vs REC modes:** LoomTrak starts in JAZZ (EDIT off, REC off), where MIDI
and piano keys only audition. **EDIT ON** (amber pattern border, toolbar
`EDIT ON`, status `EDIT`) enables step entry and manual edits; while stopped or
paused, note entry writes the current instrument number and advances by the
current **edit step** (0–64 rows; default 1). Use `Ctrl+1`–`9` to jump every
2nd/4th/etc. row, `Ctrl+0` to stay on the same row, and `Ctrl+-`/`Ctrl+=` to
adjust. The status bar shows `STEPn`. Note-off entry and MIDI step entry use
the same step. **While playback is running, EDIT alone does not write notes**
(keys audition only and show a “press REC” hint); arm **REC** (`Ctrl+R`, red
border) for live recording at the playing row. Out-of-range notes are skipped
by transposition; notes outside the current selection are untouched.
Interpolation needs a selection spanning at least two rows: if the first and
last rows have set-volume cells (or the same effect), the rows between them are
filled linearly.

**Live recording (`REC` / `Ctrl+R`):** while the song, pattern or Jam is
playing (not paused) on the `F2` Pattern screen, armed REC writes incoming MIDI
and computer-keyboard notes on the selected channel at the playing pattern and
row, using the selected instrument. Recording is quantized to the current row,
works even when the cursor is in a non-note column, and does not move the edit
cursor. On key release, `OFF` is written at the release row when it is later
than the note-on row and the cell is still empty (MIDI sustain delays this
until pedal-up). The pattern grid gets a red border while armed (amber when
EDIT is on without REC), the status bar shows `REC`, and stopping playback
clears held-note tracking. Every recorded write pushes an undo snapshot. With
REC off, playback keys audition only; stopped EDIT step entry and manual edits
are unchanged.

**Line editing:** in EDIT mode, `Insert` inserts a blank row in the current
channel at the cursor (shifting rows below down and dropping the last row);
`Shift+Delete` deletes the cursor row and shifts rows below up (clearing the
last row). Both are undoable with `Ctrl+Z`.

**Pattern toolbar:** the clickable strip under the rows shows `TOOLS`, edit
`STEP -/+`, `WRAP`, `REC`, `CP:` copy scope, `CHORD` + chord type, `EDIT`,
`UNDO`/`REDO`, `PLAY SEL` (loop-preview the selected rows/channels) and the
current selection size. A selected block is outlined by a frame whose
bottom-right `Loop?` checkbox arms `F5` to loop-preview that block with only its
channels audible; `PLAY SEL`/right-click loops the block immediately and
auto-ticks `Loop?` (single-cell selections have no frame, so only they skip
this). The `▼` / `▲` buttons beside it transpose the selected notes
(scale-locked when `LOCK` is on; Shift+click transposes a full octave). Clicking the chord-type button (e.g. `MAJOR`,
`OCTAVE`) opens a drop-up menu above the toolbar listing all eight types with
the current type marked `*`; hover highlights a row, clicking selects and closes
it, `Up`/`Down` + `Enter` navigate, and `Esc`/clicking outside/switching tabs
closes it (`Ctrl+Shift+H` still cycles). Other buttons trigger the same action
as their shortcut. The sidebar Inspector also shows global Undo/Redo buttons
with history counts on every screen.

**Pattern Tools (`Ctrl+P` / `TOOLS`):** operate on the current block selection
(`Shift+Arrows` or mouse drag). The modal lists FILL DOWN (repeat the selected rows down to
`End row`), REVERSE (reverse selected rows per channel), FADE OUT / FADE IN
(write a linear set-volume ramp across selected rows using the top/bottom
volume or 64), ECHO (repeat selected non-empty cells with `Offset` rows,
`Copies`, and `Decay %` applied to set-volume), LOG INTERP (logarithmic
volume interpolation between matching set-volume endpoints; effects stay
linear), HUMANIZE (seeded deterministic velocity jitter, `EDx` timing delay
and optional `8xx` pan jitter) and GROOVE (odd-row swing `EDx` delay, accent
every N rows with row offset/boost, ghost-note cycle/offset/velocity). Timing
and swing skip cells whose effect column already holds another effect; pan
jitter applies only when the effect column is free. Use Up/Down to choose a
tool, Tab to switch controls, Left/Right or the `-`/`+` buttons to adjust,
Enter to apply, Esc to close. Applying without a selection shows an inline
error and keeps the dialog open. Each apply pushes one undo snapshot.

**Pattern wrap (`Ctrl+W` / `WRAP`):** when note/note-off entry advances past
the last row, off returns to row 0 of the current pattern; on continues into
the next order/pattern at the exact offset (and wraps in place at the last
order).

**Chord mode (`Ctrl+H` / `CHORD`):** spreads notes across the current and
following channels using the selected chord type (pick MAJOR, MINOR, DIM, SUS4,
SUS2, MIN7, MAJ7 or OCTAVE from the type button's drop-up menu, or cycle with
`Ctrl+Shift+H`). Applies to keyboard/MIDI step entry, note-off entry and live
recording; notes outside C-0..B-7 or beyond the last channel are skipped, and
live note-offs cover the same chord channels.

**Playback follow:** while playing, the pattern view automatically keeps the
active row centered vertically and scrolls the pattern stream continuously
pixel-by-pixel using the engine's sub-row progress rather than jumping one full
row at a time (musical row events remain row-quantized). Rows from the previous
and next order/pattern are shown dimmed above and below the current pattern so
the grid rotates continuously through the playhead; on a looping song or
repeated/looped pattern those neighbours wrap around and the rows flow across
pattern and order boundaries without snapping. The soft translucent red
playhead band stays centered while the pattern scrolls through it. Rows and
notes illuminate softly as they pass through the band: row numbers blend
smoothly toward yellow and note/instrument/volume/effect glyphs warm strongly
toward pale golden-cream light by their overlap with the band (including the
normally-yellow instrument digits), so every column lights up clearly and
smoothly without flipping abruptly or bouncing on row switches. During
playback, text on rows outside the playhead band is dimmed 20% (not shown as
strongly) so the currently active row stands out more clearly; when stopped,
editing text returns to full brightness. Pausing snaps the centered view to the
exact paused row; pausing/stopping restores the yellow row-number highlight
(paused playhead row, or the cursor's selected row when stopped) so the line is
clear when motion stops. Starting playback re-enables follow. Scrolling the
pattern with the mouse wheel or clicking an order while playing pauses follow
so you can browse freely; press `Ctrl+F` to toggle/re-enable it.

**Block selection:** drag the mouse across the pattern grid (or use
`Shift+Arrows` / `Shift+click`) to select a rectangular block; dragging past
the top or bottom edge auto-scrolls the pattern while extending the block.
Clicking a channel header selects that channel's whole track. Selected cells
are highlighted in deep blue and the edit cursor stays visible inside the block. Copy/paste and clearing operate on whole
cells (all columns: note, instrument, volume, effect/param). Paste anchors the
block at the cursor cell/channel and clips to pattern bounds.

**Track clipboard and copy scopes:** `Ctrl+Shift+C` / `Ctrl+Shift+X` /
`Ctrl+Shift+V` copy, cut and paste the entire current channel track without
needing a selection; whole-track paste starts at row 0 of the destination
channel and clips to pattern bounds. `Ctrl+Shift+F` cycles the copy scope
shown as `CP:...` in the status bar and Inspector: `ALL` copies note,
instrument, volume and effect+param; `NOTE+INS` copies note+instrument only;
`NOTE` copies only the note column. The scope is stored with the clipboard at
copy time and applies to both block and track operations: pasting merges only
the fields in scope, leaving target instrument/volume/fx untouched as
appropriate, and cutting clears only those fields.

**Channel navigation:** the pattern editor shows 8 channels at a time, with
alternating subtle background shading on even-numbered lanes (CH02, CH04, ...)
while odd lanes stay darker so columns are easier to distinguish. Row
backgrounds also mark beats: every 4th row has a subtle full-row band and
every 16th row (0, 16, 32, ...) is slightly stronger, echoing the row-number
colors so you can trace the current line across all channels. The
strip under the rows (`< CH 01-08/16 [thumb] >`) is a live horizontal channel
scrollbar: click the arrows to step one channel, click the track to jump,
drag the thumb, or use a horizontal wheel/trackpad swipe over the pattern grid.
Scrolling brings the cursor into the visible window so you can keep editing
immediately; `Tab` and `Shift+Tab` still cycle channels and wrap around.

### FX Assist (`Enter`)

Pressing `Enter` in the Pattern editor opens a retro-styled **FX ASSIST**
overlay for the cursor cell. It writes the same standard XM effect/parameter
byte that manual hex typing would, but lets you work with names and real
values:

- **Effect picker:** all 40 supported entries (`0`–`9`, `A`–`D`, `E1`–`EE`,
  `F`, `G`, `H`, `K`, `L`, `P`, `R`, `T`, `X1`, `X2` plus SID `Y`/`Z`) are
  visible in two color-coded columns (pitch, volume, pan, timing, sample/FX/SID). Existing
  cell effects load into their matching entry; empty cells remember the last
  effect you used (initially *Set Volume*).
- **Human-friendly parameters:** each effect exposes one or two controls with
  sliders, `-`/`+` steppers and large readouts:
  - `0` Arpeggio → X/Y semitone offsets; `4`/`7` Vibrato/Tremolo → speed/depth
  - `C`/`G` volume → `0..64`; `8` Panning → `L… CENTER …R`; `P` → right/left
  - `D` Pattern Break → decimal row `0..63` (written as BCD `D32` for row 32)
  - `F` → `Speed 1..31` or `BPM 32..255` automatically; `B` → order number
  - `E1`–`EE`/`X1`/`X2` → fixed sub-command with just the nibble exposed
  - `9` Sample Offset shows the ×256-frame step; `R`/`T` expose both nibbles.
- **Fast input:** click or drag sliders; use `-`/`+`; click quick fraction
  chips (`0`, `25%`, `50%`, `75%`, `MAX`; numeric values for nibbles) or press
  `1`–`5`; click curated effect presets such as *Major/Minor/Octave* arps,
  vibrato depth presets, pan positions, volume levels or `BPM 125/150`.
- **Keyboard:** `Up`/`Down` (and `PgUp`/`PgDn`, `Home`/`End`) choose an effect;
  `Tab` switches between the two controls; `Left`/`Right` (or `-`/`=`) step the
  active control; mouse wheel adjusts the control under the pointer. `Enter`
  applies and closes, `Shift+Enter` applies and advances one row with the
  overlay still open (great for programming an effect column quickly), `Esc`
  cancels, and **CLEAR FX** removes the cell's effect.
- **Live preview/summary:** the panel shows the resulting 3-character cell FX
  (`037`, `C30`, `D32`, …), a plain-English summary and the target
  pattern/row/channel before you commit. Applying pushes an undo snapshot, so
  `Ctrl+Z` restores the previous cell.

FX Assist edits the effect column; volume-column shortcuts (`V`, `D/U`, `F/G`,
`S/W`, `P`, `L/R`, `T`) remain direct one-letter entries.

### Starter Kit

The F3 instrument bar and Sample child header include a **`Starter Kit`** button
that opens a 20-row scrollable picker of the 28 kit sounds. Click a row or use
the mouse wheel / scrollbar / `Up`/`Down`/`Home`/`End` to select and preview a
sound (single click auditions only); **`PREVIEW [Space]`** replays it, and
**`ADD LAYER [Enter]`** (or `Enter`) adds the selected sound as an **audio
layer** to the current instrument (undoable, 16-layer limit; legacy SID
instruments convert to a layer first). `Esc`/CLOSE closes and stops the preview.
The **Add Instrument → Starter Kit** option still
loads the full 28-instrument bank into slots 01–28: on a fresh module it loads
immediately, while on a non-empty module it asks for confirmation and replaces
only slots 01–28 (patterns, orders and later instruments are kept). Instrument
groups inside slots 01–28 are dropped, and a group spanning past slot 28 is
trimmed to its kept slots.

- 01–12 Drums: Kick Tight, Kick Deep, Snare, Clap, Rimshot, Closed Hat, Open Hat,
  Ride, Crash, Tom Low, Tom Mid, Tom High
- 13–16 Bass: Sub Bass, Saw Bass, Square Bass, Acid Bass
- 17–20 Leads: Pulse Lead, Saw Lead, Square Lead, Chip Lead
- 21–25 Pads/Keys: Warm Pad, String Pad, Organ, Bell, Pluck
- 26–28 FX: Riser, Downlifter, Impact

All samples are deterministic code-generated oscillators/noise/envelopes
(looped waveforms for bass/leads/pads/pluck, one-shots for drums/Bell/FX) with
sample maps set to the instrument's sample. `loomtrak samplepack [DIR]` writes
them as 16-bit 8363 Hz WAV files (`01_kick_tight.wav` … `28_impact.wav`),
matching each sample's PCM layout (mono WAV for mono samples, stereo WAV for
interleaved stereo samples; the current Starter Kit is all mono), plus a
pre-filled `starter.xm`. `DIR` defaults to `starter-kit`.

### Sound Lab (instrument designer)

![Sound Lab with Loom3 rotary-knob faceplate](../assets/screenshots/soundlab.png)

Open with `Ctrl+Shift+D`, **New** in the F3 layer toolbar (choosing Synth/Drum/FX/SID/LOOM3),
double-clicking a generated/SID/Loom3 layer, or **Add Instrument → New Instrument in
Sound Lab** (`L`). All five engines render retro pixel-art **rotary-knob faceplates**
(vertical drag or mouse wheel on any knob; `Tab` / `Left` / `Right` / `-` / `+` also
adjust). The modal is context-aware:

- **New instrument (`NEW INSTRUMENT → Ixx`)** on an empty/starter path:
  engine tabs `SYNTH | DRUM | FX | SID | LOOM3` load an `INIT` draft; the browser
  shows only presets for the selected tab (Synth 14, Drum 14, FX 12, SID 24,
  Loom3 10; 74 total, 20 visible rows, wheel and scrollbar scroll). Clicking a
  preset (or `Up`/`Down` within the active bank) selects and immediately previews
  it; Loom3 updates the live preview patch continuously as knobs turn. LOOM3's
  faceplate has 15 rotary controls: cutoff, resonance, env mod, decay, accent,
  drive, pre-drive, filter attack, amp decay (HOLD at 100), amp release, slide
  time, key tracking, pulse width, sub level and accent decay.
  **SAVE PRESET [P]** opens an inline name prompt and writes the current
  recipe to the per-user `presets` file (name max 22 chars; same name
  replaces); custom entries follow the built-ins with `*` and green text and
  participate in the same scrollable list (wheel, scrollbar, Up/Down/Home/End).
  `Enter` /
  **CREATE INSTRUMENT Ixx** allocates the free slot, selects it and closes the
  dialog (one undo step).
- **Edit SID (`EDIT Ixx / SID`)**: selecting a live ChipTune/SID instrument and
  opening Sound Lab loads its persisted `SidPatch` fields (including imported
  `legato`, ring modulation, oscillator sync and Mod Pitch), locks the engine
  tab, and `Enter` / **APPLY TO Ixx** updates the patch in place. Hidden
  per-cell SID automation is untouched. **SAVE AS NEW [Shift+Enter]** copies
  the edited patch into a free instrument.
- **Edit generated sample (`EDIT Ixx / Sxx`)**: Synth/Drum/FX samples store a
  generator recipe in `.loomtrak` (`SNDG` trailing chunk). Opening Sound Lab
  restores model/parameters, locks the engine, and **APPLY TO Ixx/Sxx** [Enter]
  regenerates PCM/loop while preserving sample name, volume, pan, finetune,
  relative note and the instrument's sample map/envelopes/vibrato.
  **SAVE AS NEW [Shift+Enter]** creates a free-slot copy; **ADD LAYER
  [Ctrl+Enter]** appends the sound as a new sample in the same instrument.
- **Audio sample (`AUDIO SAMPLE Ixx/Sxx`)**: imported WAV/MP3/FLAC and other
  PCM without a recipe open read-only with **SAMPLE EDITOR [Enter]**,
  **NEW INSTRUMENT [N]** and **ADD SAMPLE TO Ixx [A]** actions.

Model tabs in new/add modes start an `INIT` draft (`Init Synth`, `Init Drum`,
`Init FX`, `Init SID`); `INIT [I]` resets the current engine, `Shift+R` (`RESEED`)
rerolls noise seeds for non-SID models (plain `R` plays a piano note). The right
inspector groups controls under section labels and shows waveform preview, frame
count, `LOOP`/`ONE-SHOT` or `SID LIVE` badge, context/legato line and inline
errors.

Keys: `Up`/`Down`/`PgUp`/`PgDn` move within the active engine's presets,
`Home`/`End` jump to the engine's first/last preset, `Tab`/`Shift+Tab` select a
parameter, `Left`/`Right` (or `-`/`+`, `[`/`]`, `-`/`=`) adjust (`Shift` = 5×),
`Space`/MIDI/Launchkey audition. The tracker piano keys `Z S X D C V G B H N J M`
(lower octave) and `Q 2 W 3 E R 5 T 6 Y 7 U` (upper octave) also play the current
sound at the current Pattern octave, with release stopping the preview;
`Shift+Up`/`Shift+Down` changes the preview octave. `Enter` create/apply,
`Shift+Enter` save as new, `Ctrl+Enter` add layer, `Esc` close and stop preview.
Audio view uses `Enter`=Sample editor, `N`=new instrument, `A`=add generated
sample, and the same piano keys preview the sample except `N`. Inline errors
cover full instruments (128), 16-sample instrument limit, stale target slots
and non-sample/SID incompatibilities.

Engines and presets:
- **Synth (Loop ON, 64-frame looped waveform):** Sub Sine, Saw Bass, Pulse
  Lead, Chip Square, Warm Pad, Hollow Pad, Acid Bass, Organ, Brass Synth, Deep
  Triangle; controls Waveform (Sine/Triangle/Saw/Square/Pulse), Loop,
  Harmonics 1–16, Pulse Width 5–95%, Sub Mix 0–64.
- **Synth (Loop OFF, one-shot):** Synth Pluck, Soft Bell, Pluck Square, Glass
  Pluck; adds Pitch Start/End (-24..+24 st), Pitch Time 5–500 ms, Attack
  0–300 ms, Decay 0–100%, Length 40–2000 ms.
- **Drum:** Kick, Snare, Clap, Hat, Tom, Kick Deep, Rimshot, Closed Hat, Open
  Hat, Ride, Crash, Tom High, Clave, Cowbell; Pitch Start/End 30–2000 Hz,
  Pitch Decay 5–500 ms, Length 30–1500 ms, Body Decay 10–1000 ms, Noise Mix
  0–64, Noise Decay 5–500 ms, Noise Tone 0–100%, Click 0–64, Seed 0–255.
- **FX:** Riser, Downlifter, Noise Sweep, Laser, Whoosh, Reverse Swell, Siren,
  Alarm, Sub Drop, Radio Static, Zap, Air Burst; Duration 100–2000 ms,
  Start/End 40–4000 Hz, Tone Mix 0–64, Noise Filter 5–100%, Seed 0–255.
- **ChipTune / SID (24 presets):** SID Bass, SID Lead, SID Pad, SID Arp, SID
  Snare, SID Chip Hit, SID Sub Bass, SID Acid Bass, SID Pluck, SID Brass, SID
  Strings, SID Organ, SID Flute, SID Bell, SID Chime, SID Pulse Bass, SID
  Growl, SID Sweep Pad, SID Stab, SID Ring Lead, SID Sync Lead, SID Hi-Hat,
  SID Noise Perc, SID Chip Drum; Waveform 0–7
  (TRI/SAW/SAW+TRI/PULSE/PULSE+TRI/PULSE+SAW/ALL/NOISE),
  Pulse Width 5–95%, ADSR nibbles 0–15, Filter Cutoff 0–2047, Resonance 0–15,
  Filter Mode (OFF/LOW/BAND/HIGH/NOTCH), Filter Env Amount -100..+100%, Filter
  Env Decay 0–255 frames, PWM Rate 0–255, PWM Depth 0–100%, Chip/Clock
  (6581/8580 PAL/NTSC), plus imported legato mode. SID pattern automation:
  `Yxx` sets pulse width % (`FF` restores patch), `Zxx` sets cutoff `xx*8`
  (`FF` restores). `.loomtrak` stores live SID layer recipes (`SNDG`, with
  `SIDI` retained for legacy instrument-level patches) and exact hidden cell
  automation (`SIDA`/`SIDM`); XM export bakes 16 multisamples; MOD bakes one
  C-4 sample.

Recipe persistence: `.loomtrak` appends an `SNDG` chunk keyed by
(instrument, sample) containing every Synth/Drum/FX recipe; XM/MOD exports bake
plain PCM and lose recipes. All parameters/clamping and generation are
deterministic for a given seed. Create/Apply/Save-as-new/Add-layer and recipe
edits join the global undo stack. `--dialog soundlab` opens the dialog for
headless screenshots/tests.

### Instrument editor

![Add Instrument chooser](../assets/screenshots/add-instrument.png)

- The persistent sidebar **INSTRUMENTS** panel lists all 128 instrument slots
  (`01`–`80` hex) with instrument names (or first sample name when unnamed) and
  non-empty sample counts. Click or wheel to select an instrument; the list
  scrolls to follow selection and supports scrollbar click/drag. Unused slots
  show `--`. Instrument names include MOD sample names, making embedded module
  author messages easy to read. Shift-click rows to select a range, then
  `Ctrl+G` on `F3` (or with a sidebar range selected anywhere) creates a
  named collapsible instrument group; click a header to select it and click its
  arrow or use `Ctrl+Shift+G` to toggle. Drag instrument rows to reorder or
  regroup: dropping on an upper/lower row half inserts before/after that slot,
  a group header appends into the group, and ungrouped rows remove the
  instrument from its group; slot references in patterns and GRID columns are
  remapped, group ranges stay contiguous, and the move is undoable (`Esc`
  cancels while dragging). Double-click an instrument row to jump straight to
  its sound editor (Sound Lab for a single generator/SID layer, Sample editor
  for a single audio layer, New Layer chooser for an empty slot, or the F3
  layer hub for multi-layer instruments), or right-click an instrument row to
  rename it from the list (undoable). Double-click a group header to rename the
  group; these work on any screen (no `F3` switch needed). With a header selected and the INSTRUMENTS list focused, `Del` and
  the sidebar `-` button ungroup it on any screen (immediate and undoable;
  instruments keep their slots); on the Instrument screen (`F3`), `Enter`/`Space`
  toggles, `R` renames and `Backspace` also ungroups (other screens keep their own
  Space/R key behavior). Groups
  use a trailing `IGRP` chunk in `.loomtrak` projects and are
  ignored by XM/MOD export. The panel header also has **+** and **-** buttons:
  **+** opens the **Add Instrument** chooser — **new blank** (first empty
  slot), **import audio as new instrument** (empty slot + WAV/MP3/FLAC multi-select browser; one instrument per file, optional `GROUP IMPORTED` sidebar group), **Starter
  Kit** (28 instruments, with replacement confirmation), **New LOOM3
  instrument** (built-in + custom LOOM3 preset picker creating a standalone
  Loom3 instrument in one undo step), or the five default **drum kits** (BOOM,
  PUNCH, LO-FI, ELECTRO, CRUNCH; ten instruments + sidebar instrument group
  only, no channels/GRID). Dialog shortcuts: `Enter`/`L` (Sound Lab), `N`, `W`,
  `S`, `A` (LOOM3), `1`–`5` (kits), `Esc`. **Shift+click** selects a contiguous range; **Ctrl+click**
  toggles individual rows for a cherry-picked multi-selection (contiguous sets
  still group with `Ctrl+G`; non-contiguous ones report that a contiguous range
  is needed); `Esc` clears. **-** clears all selected non-empty instruments
  after one confirmation (samples, sample map and envelopes; pattern notes stay
  untouched) as one undo step. With a group header selected, **-** asks you to
  select an instrument first. Pressing `Delete` while the sidebar INSTRUMENTS
  list has focus (after clicking in that panel) opens the same removal
  confirmation on any screen, including Grid; clicking elsewhere returns Delete
  to the active editor. On the Instrument screen `Delete` also removes the
  selected instrument(s) when no envelope point is selected (a selected
  envelope point takes priority).
- **Instrument bar (top):** `INS xx/80`, `<`/`>` instrument switch, name,
  **Rename INS**, **New INS**, **Dup INS** and **Starter Kit** live in a
  full-width bar above the panels. The left **INSTRUMENT** panel has
  **ENVELOPE** and **MAP** tabs (click or `PgUp`/`PgDn` to switch); the right
  **layer workspace** holds the 16-slot **LAYERS** rack, toolbar and adaptive
  **layer inspector**.
- **ENVELOPE tab:** click the graph to add a point (envelopes switch on
  automatically); drag points to edit them. Points stay sorted by tick;
  `Delete` removes the selected point or right-click removes the hovered point
  (minimum two points remain). `ON`/`SUS`/`LOOP` toggle flags; `PTS` shows the
  active point count.
- Piano keys (`Z S X D C V G B H N J M` and `Q 2 W 3 E R 5 T 6 Y 7 U`, with
  `[`/`]` changing octave) preview the selected instrument using the current
  sample map. Hold a key to sustain a looped sample; releasing stops it.
  Volume/panning envelopes and auto-vibrato are applied to previews; fade-out
  runs when a note is keyed off (`OFF`/`1`/`Kxx`) during pattern/song playback.
- **Live layer preview (bottom panel):** shows the selected layer with loop
  region shading, grid, two-tone min/max waveform, frame/loop readout and a
  yellow playhead. **LMB click/drag on the waveform moves the playhead** (live
  seek while playing, or moves the paused needle when stopped), and `Space` or
  **PLAY/PAUSE [Space]** toggles play/pause from the playhead at C-4; pausing
  leaves the needle in place so Space resumes from there. Clicking any layer
  cell in the **LAYERS** list selects and previews it directly, and clicking
  an instrument row in the sidebar **INSTRUMENTS** list selects it and
  previews its C-4 mapped sample (another item switches, the same item
  restarts). Looped samples wrap
  (forward) or bounce (ping-pong) the playhead inside the loop; one-shot
  previews stop at the end and remember the cursor position for the next play.
- `Tab` switches between volume and panning envelopes; `PgUp`/`PgDn` switch the
  ENVELOPE and MAP tabs. The `VOL`/`PAN` buttons
  select the active envelope; `ON`, `SUS`, `LOOP` toggle flags. Keyboard
  shortcuts when no field is selected: `Shift+V`/`Shift+P` select envelope,
  `Shift+E`/`Shift+S`/`Shift+L` toggle On/Sustain/Loop (plain letters are
  piano keys).
- `SUS`, `LPS`, `LPE`, `FADE`, `SWP`, `DEP`, `RATE` are clickable numeric
  fields — click and type digits (decimal for envelope indices, hex for fadeout
  and vibrato values). `Enter` or `Esc` finishes editing; `Backspace` deletes
  the last digit. `VIB` cycles sine/square/ramp+/ramp−.
- **Sample Map (MAP tab):** 96 framed cells = octaves 0–7 (rows) × C, C#, D, … B (columns).
  Each cell stores the sample slot in hex; yellow digits with a brighter frame
  mark cells mapped to the selected sample, a subtle blue frame marks other
  mapped notes, and unmapped cells stay dim. A single click cycles one cell,
  pressing and dragging **paints** the
  selected sample across every visited cell (one undo step per drag), and the
  **`MAP ALL`** button assigns all 96 notes to the selected layer in one undo
  step. Adding a first sample to an empty instrument auto-maps all notes to
  sample `00`; adding a later sample keeps existing mappings and shows a hint to
  map notes via the MAP tab or MAP ALL. (F3 piano/MIDI keys follow the map; the Sample child editor (double-click an audio layer) previews the selected sample directly.)
- The vertical **LAYERS** rack holds up to 16 mixed source layers per
  instrument: audio samples plus generated Synth/Drum/FX and live SID/LOOM3
  patches (SID layers play through the SID engine per mapped note; legacy
  single SID instruments appear as one virtual SID layer and convert to a SID
  layer when mixed or mapped). Rows carry a type badge (`AU` / `SY` / `DR` /
  `FX` / `SD` / `L3`); empty slots show as dim slots. Single click
  selects/previews; double-click opens the type-specific editor: generated/SID
  layers open Sound Lab in edit mode, audio layers open the Sample child editor
  (`BACK`/`F3` returns). The toolbar below the rack offers **New** (chooser for
  Synth, Drum, FX, SID or LOOM3 then matching parameter/preview editor, or
  **RECORD (6/R)** to capture a new layer into the current instrument with
  Slice After armed),
  **Import** (single file, or multi-select marked files as additional samples),
  **Record**, **Name** (rename selected layer), **Dup Layer** (append a copy of
  selected layer), **Delete** and **To New INS** (move selected layer into a
  new instrument mapped to all notes). The instrument bar above offers
  **New INS** (add an instrument), **Dup INS** (copy the current instrument to
  a free slot with a ` Copy` name) and **Starter Kit** (28-sound picker that
  adds the chosen kit sound as an audio layer). All are undoable; `To New INS`
  removes the layer from the source instrument and remaps its sample map.
- **Adaptive layer inspector:** the panel right of the rack shows the selected
  layer's controls. Audio layers expose volume, finetune, panning, relative
  note, loop mode, loop start/length, storage bit depth and frame count with an
  **EDIT SAMPLE [Enter]** button. Generated/SID/LOOM3 layers show their model
  and key patch controls (waveform, pulse width, attack, etc.) plus VOL/FIN/PAN/
  REL mix fields and an **EDIT PATCH [Enter]** button. Empty instruments show a
  **NEW LAYER** button. Double-clicking a layer, pressing `Enter`, or clicking
  **EDIT [Enter]** on the LAYER PREVIEW strip opens that layer's editor (audio
  layers → Sample editor; generated/SID layers → Sound Lab).

### Sample editor

- **Waveform workspace:** a framed panel with zoom toolbar (`-`, zoom
  `1x`–`64x`, `+`, `FIT`, `<`, `>`), time ruler, loop lane, selection lane and
  taller mono/stereo body. `WHEEL` scrolls a zoomed view by quarter-view steps,
  `Shift+WHEEL` zooms preserving the centre, `-`/`+` zoom, `0` fits, `[`/`]`
  scroll. Selection and loop drags map through the visible frame window; the
  playhead draws in view or as an edge arrow when outside a zoomed view.
- Drag in the waveform body to select a range; the selection lane shows
  `start..end (frames)` and Delete clears it. Drag in the **loop lane** to set
  `loop start`/`loop length` (forward loop); handles show the active loop.
- **Tabbed SAMPLE INSPECTOR** (click tabs or `PgUp`/`PgDn`):
  - **EDIT** — `SLICE...`, `Trim`, `Normalize`, `Reverse`, `Crop`, `Silence`,
    `Fade In`, `Fade Out`, `Amp+`, `Amp-`, `ClrSel`.
  - **LOOP / FX** — `Loop:` cycles Off → Forward → Ping-pong; `LoopSel` (loop
    from selection), `LoopOff`, `Bits:` 8/16; stereo `Mono`, `Swap`,
    `To M/S`, `To L/R`, `Narrow`, `Widen`.
  - **PARAMS** — `VOL`, `FIN`, `PAN`, `REL`, `LOOP START`, `LOOP LENGTH`
    numeric fields (click, type digits, Enter/Esc).
  - **INFO** — frames, native duration, peak/RMS/DC, correlation, zero
    crossings, loop, selection, view/zoom and parameter summary.
- **Record (F3 layer toolbar or Sample header):** opens **RECORD AUDIO**
  (`--dialog record`), a card-based modal with input stream line, device list +
  `RESCAN`, framed L/R **INPUT LEVELS** card, **TIME** card with frames,
  destination buttons and **SLICE AFTER** (`S`, default ON). The last chosen
  input device is remembered in settings (`input_audio_device`) and restored
  when the list arrives; System default clears it. Select an empty instrument
  slot first (or **New INS**) to place a **NEW INSTRUMENT** take in that exact
  slot; **CURRENT INSTRUMENT** adds the take as a new sample/layer to the
  selected instrument. Device listing and CPAL input-stream opening run on
  background threads with timeouts (the dialog stays responsive; the device
  list only shows real ALSA PCM hardware and scrolls by wheel/clickable
  scrollbar), opening the chosen device (row 0 = system default; click or
  `Up`/`Down` switches, `R` rescans; a failed/timed-out system default falls
  back to the first hardware input) and showing live L/R peaks, elapsed time
  and frames. **NEW INSTRUMENT** / **CURRENT INSTRUMENT** (`T` or buttons) sets
  the destination. `Enter`/`Space` or the big button arms/stops; stopping
  converts the take (first two channels as interleaved stereo when available,
  otherwise mono; input rate folded via `rate_to_relnote`), inserts and selects
  it as one undo step, and either closes or — when **SLICE AFTER** is ON —
  switches to the Sample editor and opens the Slice dialog on the new take.
  `Esc`/`CLOSE` discards the take. Opening Record stops transport and previews
  first.
- **Render (header):** opens **RENDER TO SAMPLE** (`--dialog render`), an
  offline bounce at 44.1 kHz stereo into a normal sample. **PATTERN** renders
  the current pattern through the live mixer snapshot (master, faders,
  pan/width, mute/solo); **CHANNEL** renders the same pattern with only one
  channel audible while keeping its fader/pan/width (channel picked with
  `<`/`>` or `Up`/`Down`); **SONG** renders the full order list once with
  arranger lanes, capped at 2:00. **NORMALIZE** (`N`) scales peak to 0.95 after
  the short end fade; destination is **NEW INSTRUMENT** or **CURRENT
  INSTRUMENT** (`T`). `Enter`/RENDER confirms, inserts the sample as one undo
  step and closes; `Esc`/CANCEL closes without rendering. Errors stay in the
  dialog.
- **Slice Sample dialog:** the waveform preview shows the active region
  highlighted, numbered slice boundaries and a clickable slice bar strip at
  the top. Click a slice-bar segment (or a waveform slice in auto modes) to
  select and audition that slice; `Space` or **PLAY SLICES** plays all slices
  in sequence with a live playhead (`STOP PREVIEW` stops; changing the plan
  also stops a running audition). With a slice selected, `Delete`/`Backspace`
  or **REMOVE SLICE [Del]** drops it from the plan: its region is shaded and
  skipped in the output, remaining slices keep their original audio and are
  renumbered, and the summary updates (at least 2 slices must remain;
  removals persist across option/destination toggles and reset when a slicing
  parameter changes). Transient sensitivity is a rotary knob (1.0–9.0 readout
  with one decimal; drag or wheel to change smoothly in 0.1 steps;
  `Left`/`Right` also adjust it). Modes:
  **TRANSIENT** runs a 20 ms RMS attack detector (minimum ~35 ms spacing,
  adaptive flux threshold interpolated smoothly by the continuous
  `SENSITIVITY` knob 1.0–9.0 in 0.1 steps; drag vertically, wheel, or
  `Left`/`Right`), refines each onset, drops a silent lead-in before the first
  hit and keeps the strongest `MAX SLICES` (2–16); **BEAT GRID** cuts every 1/16, 1/8, 1/4, 1/2 or 1 bar
  using `BPM` and `sample_native_rate(rel_note, finetune)`; **EQUAL PARTS**
  splits into 2–16 equal pieces; **MANUAL** stores interior frame markers from
  waveform clicks (64-frame minimum spacing). `REGION` chooses a waveform
  selection or the whole sample; `ZERO-SNAP` moves interior boundaries within
  ±2 ms to the quietest frame; `EDGE FADE` applies 1.5 ms fades; `NORMALIZE`
  scales each slice peak to 0.95. Destinations: **MERGED INSTRUMENT** copies
  slices into the first empty instrument with `sample_map[48 + i] = i`, loop
  off, and `rel_note = source.rel_note - i` so each mapped note plays at source
  speed. **INSTRUMENT GROUP** allocates a contiguous run of free, ungrouped
  slots, names/creates one single-sample instrument per slice (native
  `rel_note` at C-4, `sample_map` all zero) and adds a sidebar
  `InstrumentGroup`; **CREATE GRID** then calls
  `grid::create_from_instrument_group`, growing channels and adding the grid's
  channel group and switching to the GRID screen. **SPLIT INTO LAYERS** (`D`
  cycles destinations) replaces the selected source layer with one layer per
  slice inside the same instrument (other layers are kept, indices and
  `sample_map` remapped, slices mapped from C-4 with pitch-compensated
  `rel_note`; capacity is 16 layers after replacing the source loss). More
  than 16 slices, missing contiguous slots/channels or insufficient layer
  capacity blocks Apply with the reason shown. The instrument(s), layers,
  group, channels/grid and slot allocation are one module undo step; MERGED
  and GROUP leave the source sample untouched while SPLIT INTO LAYERS undoes
  back to the original layer(s).
- **Stereo samples:** mono samples keep the single waveform lane; stereo samples
  (imported WAV/MP3/FLAC, stereo-flag XM or IT samples) draw stacked cyan L and
  green R waveform lanes, show `STEREO` with per-channel RMS/DC, peak and L/R
  correlation in the INFO tab, and expose whole-sample mid/side tools (LOOP/FX tab):
  `Mono` (downmix L+R), `Swap` (swap L/R), `To M/S` (encode L=Mid, R=Side),
  `To L/R` (decode Mid/Side back to L/R), `Narrow` (side ×0.75) and `Widen`
  (side ×1.25). Each is one undoable step; selection edits (crop, silence,
  fades, normalize, amplify, reverse, loop) preserve L/R frame pairing.
- Numeric fields for volume, finetune, panning, rel. note, loop start and loop
  length live in the **PARAMS** tab and work like the instrument-editor fields.
- With no field selected, piano keys preview the currently selected sample
  directly (rather than following the instrument's sample map); the header
  **`PLAY [Space]`/`PAUSE [Space]`** button (or `Space`) toggles play/pause
  from the preview playhead at C-4. The waveform body draws a moving playhead
  while the sample sounds and keeps the paused playhead after Space so Space
  resumes there; destructive edits restart an active preview from the
  beginning so the edited result is auditioned from the start.

### GRID instruments (`F4` / `Ctrl+Shift+B` / `F4 GRID` tab)

![GRID setup screen](../assets/screenshots/grid-setup.png)

![GRID editor screen](../assets/screenshots/grid-editor.png)

![LOOM3 ACID horizontal 16-step sequencer](../assets/screenshots/loom3-acid.png)

![LOOM3 STEP four-page overview](../assets/screenshots/grid-step-multipage.png)

![Pattern view with clickable L3 and GR GRID badges](../assets/screenshots/pattern-grid-badges.png)

GRID is a non-destructive step-sequencer view over ordinary pattern channels.
One GRID instrument maps one column per channel over a contiguous channel span;
multiple GRID instruments may coexist over non-overlapping spans. Attaching
never clears pattern cells, rewrites channel groups or resets arranger lanes.

| Input | Action |
|---|---|
| `TARGET CHANNELS` `<`/`>` / `Left`/`Right` (setup) | Choose the target start channel; `AUTO` / `Home` resets to append after the last channel |
| Click **RECORD AUDIO -> SLICE -> GRID** / `R` (setup) | Open Record Audio in GRID mode: new instrument + Slice After locked; stopping opens Slice over setup with Instrument Group + Create GRID defaults and the target channel; Enter lands in the GRID editor, Esc returns to setup |
| Click **SLICE SAMPLE -> GRID** / `S` (setup) | Open the Slice planner for the currently selected audio sample/recording (card shows e.g. `I01 'Recording'`, dims when none); defaults to Instrument Group + GRID + target start channel |
| Click setup group (**+** card) | Create one GRID instrument from that sidebar instrument group at the target start channel (group members become columns; sliced recordings appear as groups; nothing is cleared) |
| Click a **DRUM KITS** row | Create a built-in procedural drum kit (BOOM, PUNCH, LO-FI, ELECTRO, CRUNCH) at the target start channel + instrument group/GRID instrument |
| Click a **SID KITS** row | Create a curated live-SID kit (CHIP CLASSIC, CHIP DANCE, CHIP MELODIC, C64 3-VOICE) as live Sound Lab SID instruments in an Instrument Group + GRID at the target start channel, with per-column root notes (C-3/C-4/C-5) and song scale (or C MINOR lock default) |
| **CUSTOM [C]** / `C` (setup) | Open the custom SID kit picker: all 24 SID presets in two columns; click/`Space` marks + auditions, `Up`/`Down`/wheel selects/previews, `Left`/`Right` jump columns, `Home`/`End` jump, `C` clears, `D` restores CHIP CLASSIC marks, `Enter` builds a Group + GRID from 2–16 marked presets, `Esc` cancels |
| Click a **LOOM3 ACID** preset card (setup) | Create a standalone 1-channel LOOM3 ACID GRID named after the preset (`LOOM3 CLASSIC`, `LOOM3 SCREAM`, ...) in a free instrument slot using that built-in LOOM3 preset (`C-3`, C Minor), opening straight into horizontal 16-step `LOOM3 ACID` view; one undo step |
| **ACID SEQUENCER [A]** / `A` (setup) | Create a fresh **Loom3 Classic** instrument (`C-3`, C Minor) + standalone 1-channel GRID named `LOOM3` opening straight into horizontal 16-step `LOOM3 ACID` view |
| **ALL PRESETS [L]** / `L` (setup) | Open the scrollable built-in + custom LOOM3 preset picker in new-GRID mode; click/`Enter` creates a preset-named 1-channel GRID, `Esc` cancels |
| Click `L3`/`GR` badge in Pattern | Jump directly to `F4 GRID` for that standalone channel or grouped GRID (available on the group banner, collapsed group headers and member channels) |
| **ACID** / **STEP** toggle (editor) | Switch a Loom3 GRID between horizontal 16-step `LOOM3 ACID` mode (6 live knobs, `NOTE`/`OCT`/`GATE`/`ACC`/`SLD`/`CUT`-`RES` bars, clickable `< preset name (i/N) >` selector, `RAND`/`MUT`/`< >`/`-1`/`+1`/`-O`/`+O`/`CLR`) and vertical column view. Single-column Loom3 STEP view shows up to four `PAGE N` columns side by side (all pages visible at once); clicking or drag-painting a cell activates and edits that page, page headers select and preview just that page, plain arrows flow across page boundaries, and Shift selection stays page-local |
| **GRID title** (both views) | Click the current GRID name (`GRID:` / `LOOM3 ACID:` title) to open a scrollable list of existing GRID instruments; click a row or Enter switches to it, Esc closes |
| **< preset >** arrows / name / `I` (Loom3 ACID view) | Previous/next preset arrows immediately apply the previous/next built-in + custom LOOM3 preset as one undo step; clicking the preset name (or `I`) opens the scrollable picker starting on the current preset (click or Enter applies, Esc closes) |
| **`PLAY L3`** / **`PLAY`** button | Toggle looping preview of the active GRID page (mirrors `Space` / `F5`), placed right before **`PLAY PAT`**. In the multi-page Loom3 STEP view, preview plays all pages in sequence instead of looping one page; clicking a page header switches to a single-page loop of that page |
| `Shift+A` / `Shift+S` (Loom3) | Toggle accent (`vol 0x50`) / slide (`vol 0xF1` or `300` when combined with accent) on the active step; unaccented hits use `vol 0x40` and velocity level `7` caps at `0x47` |
| Click setup grid / **BACK TO GRID** / `Esc` | Return to an existing GRID instrument; setup lists existing GRIDs as clickable tabs |
| Editor `<`/`>` / `Tab`/`Shift+Tab` | Switch active GRID instrument in channel order (`+ GRID` reopens setup) |
| Right-click on GRID | Open the floating SOUND PALETTE popup near the pointer (column instruments plus an **OFF key-off** tile; right-click again, `Esc`, or clicking outside closes it) |
| Hover a palette swatch | Audition that instrument at its column root note and highlight the swatch; hovering **OFF key-off** auditions nothing |
| Click a palette swatch | Select that instrument as the paint color and close the popup (choosing a sound clears any OFF paint mode) |
| Click **OFF key-off** (palette) | Select key-off painting and close the popup; click/drag cells to write `OFF` and stop sustained SID/pad notes (same effect as the note picker's OFF) |
| **NOTE** button | Open the GRID note & scale picker popup (`ROOT`/`SCALE` controls — click the SCALE value `v` for a dropdown list, steppers remain — `OCT` pager, `AUTO`, note tiles) |
| Hover a note tile | Audition the active paint sound at that pitch; click a tile to set the pencil pitch (`AUTO` follows the column root) |
| **OFF** (note picker) | Set key-off as the pencil pitch; painted cells write `NOTE_OFF` (red `OFF` badge, no instrument/volume, FX preserved) |
| **FX** button / `Shift+Enter` | Open FX Assist for the selected GRID cell in GRID context (`Apply Next` advances to the next GRID step/page); changes auto-preview the draft cell, `TEST`/`Space` toggles a loop, `AUTO`/`A` toggles auto preview |
| Click a step | With the selected paint color/pitch: paint an off cell, repaint a lit cell of another color/pitch (keeping velocity/effect), or select/keep a lit cell already matching so it can be edited |
| Double-click a step | Clear the cell (note + FX; one undo step) |
| `Enter` | Toggle paint/clear on the cursor step |
| `Space` | Play/pause the GRID page preview in place (starts the page when stopped, pauses/resumes when playing; mirrors `F5`). `Shift+Space` restarts the page preview from its first step |
| Drag across steps | Paint a stroke with the selected color; the whole stroke is one undo step |
| Piano keys (`Z S X D C V …` / `Q 2 W 3 E …`) | Write a real note into the cursor step (preserves existing instrument/velocity; new cells use the selected paint color) and audition it through the active GRID sound while held — Loom3 GRIDs play the live acid voice at the snapped pitch. `Up`/`Down` pitch steps give a short preview blip |
| `K` (GRID editor) | Toggle **KEY JAM**: piano keys audition the active GRID sound (Loom3 acid voice, SID layer or sample) without writing to steps; press again for write + play; works in `ACID` and `STEP` views |
| `[` / `]` | Octave down/up for piano note entry, KEY JAM previews and the ROOT latch |
| `-` / `=` | Velocity level 1..8 of cursor step (or all lit steps in the selection) |
| **ROOT** button | Latch the selected column's default/root note; next piano key sets it (`Esc` cancels) |
| **`V8` stepper** (`-` / `+` next to PAINT) | Context velocity stepper: on a lit cursor step/selection it changes that note's velocity (label shows its level); on an empty step it sets paint velocity 1–8 for new steps (default 8); `Ctrl+Wheel` over a cell nudges the step/selection |
| `Ctrl+E` | Open the generator dialog (EUCLIDEAN / RANDOM FILL) for selection or current column × page |
| `Ctrl+Up` / `Ctrl+Down` | Rotate target block up/earlier or down/later (cyclic) |
| `F` | Flip target block vertically (reverse time) |
| `O` | Invert on/off steps in target block |
| `Ctrl+Left` / `Ctrl+Right` | Mirror target block column order left/right |
| `Ctrl+D` | Duplicate target block to next 16-step page and select it |
| `Shift`+drag / `Shift`+arrows | Select a rectangular GRID beat block (page-local columns x steps) |
| `Ctrl+C` / `Ctrl+X` / `Ctrl+V` | Copy / cut / paste the selected GRID block (`Ctrl+V` at cursor) |
| Left click after copying | Paste the copied block anchored at the clicked cell (notes, instruments and velocities travel; selection follows the pasted block; click again to stamp) |
| `Esc` | Clear the GRID selection before leaving the screen; closes setup when open |
| Column header (`CHxx-II`) / `PICK` / `I` | Open the default-instrument picker for that column |
| `+ COL` / `Insert` | Extend the GRID by one column/channel on the right (existing channel attached, or one trailing channel added); uses the active palette paint color when set, and clears stale selection/clipboard/drag state |
| `- LAST` | Detach the last (rightmost) column; the channel and its data stay (removing the final column removes the GRID instrument) |
| `Delete` / `Backspace` | Clear the selected GRID beat block, or the cursor step when nothing is selected (notes, velocity and FX; undoable) |
| `Ctrl+Delete` | Remove (detach) the currently selected GRID column |
| `Ctrl+Shift+Left/Right` | Reorder the selected GRID column left or right |
| `< PAGE` / `PAGE >` / `PgUp`/`PgDn` / wheel | Previous / next 16-row bar page |
| Horizontal scroll / `Shift`+wheel | Scroll columns when the active GRID has more than ten columns |
| `NEW PAT` | Create a new empty pattern + order and edit it in GRID |
| `Space` / `F5` / top-bar `PLAY` | Play/pause the current 16-step GRID page loop with only the active GRID instrument's channels audible |
| `F6` / top-bar `PTN` / `PLAY PAT` | Loop the full current pattern with all channels including GRID |
| `F7` | Play the song from the cursor's order/row |
| `F8` / top-bar `STOP` | End the GRID preview |
| Arrows | Move the row/column cursor; Left/Right at a GRID edge cross to the adjacent GRID instrument in channel order |

- **Setup:** the `GRID CHANNELS` selector chooses the target start channel
  (`<`/`>` or Left/Right; `AUTO`/Home appends after the last channel, shown as
  `CHxx` in the value box). The chosen group/kit attaches to
  `start..start+columns-1` (32-channel cap; a range past CH32 is refused).
  Existing channels inside the span are preserved: pattern cells are not
  cleared, channel groups are not trimmed/replaced, and arranger lane overrides
  are left untouched; existing notes in those channels appear as GRID steps.
  If no existing channel group overlaps the span, a collapsible channel group
  named after the GRID instrument is added for Pattern view and kept in sync
  with column extend/detach (removed when the GRID instrument is deleted).
  A span overlapping another GRID instrument is refused. If the start is past
  the current channel count, missing trailing channels are added empty.
  Columns map 1:1 to `base_channel + column`; rows run top-to-bottom like the
  Pattern editor. A whole instrument group maps to one GRID instrument/unit
  (lowest slot leftmost); default kits place **Kick leftmost** and **Cymbal
  rightmost**, every voice on its own channel. Headers show `CHxx-II` (channel
  + default instrument slot); the selected-column strip shows the instrument
  name and root. Ten columns fit on screen at once; wider grids show `COLS a-b/n`
  and scroll horizontally (gesture, `Shift`+wheel, or selection follow).
  Creation is undoable as one module snapshot. Multiple GRID instruments are
  listed as clickable tabs in setup; `+ GRID` opens setup from the editor.
- **Grid-only preview vs full pattern:** while on GRID, Play/`F5` calls
  `Engine::play_grid_preview` with the active GRID channel range, looping the
  current page's row range and muting channels outside that range in the mixer;
  `Stop`/`F8` clears the filter, leaving the GRID screen stops the page
  preview, and normal Play from other screens clears it automatically. The GRID
  page playhead highlights the sounding step.
  `F6`/`PTN` or **PLAY PAT** runs normal `play_pattern` on the current pattern
  (all channels, no filter); `F7` plays the song from the cursor.
- **Palette & painting:** right-click on the GRID editor opens a floating
  `SOUND PALETTE` popup near the pointer (clamped over the grid workspace;
  right-click again, `Esc`, or clicking outside closes it without painting).
  Entries are the distinct instrument slots bound to the active GRID's columns
  plus current members of the instrument group the GRID was created from
  (`grid_palette_instruments`), column order then new group members, each with
  a stable derived color, slot number and name (2 columns; popup height grows
  with the palette, plus a final red **OFF key-off** tile). Newly added
  instruments in that group become selectable paint colors without rewriting
  existing GRID columns.
  Hovering a sound swatch updates the popup highlight and auditions that
  instrument's live SID or sample voice at its matching column root note (C-4
  fallback); hovering off or over **OFF key-off** stops the audition. Clicking
  a swatch sets the paint instrument (clearing OFF paint mode) and closes the
  popup; clicking **OFF key-off** closes the popup with paint note = `NOTE_OFF`,
  so painted cells write key-off commands instead of sounds.
  Lit GRID cell bars/borders/backgrounds and column-header tints use the cell
  instrument's color; the info strip shows `PAINT <slot> <name>` with a color
  chip. Painting writes the instrument slot into the ordinary pattern cell, so
  playback and XM/MOD export are unchanged. Mouse click semantics: off cell
  paints; lit cell with a different instrument/pitch repaints preserving
  velocity and effect; lit cell already matching selects/keeps the cell (status
  hints "double-click clears"). A double-click within 400 ms on the same cell
  calls `clear_step` and removes it completely. `Enter` toggles paint/clear via
  `click_paint_step_with_note`. Drag paints cells without
  clearing; release records one undo step. Palette membership derives from the
  column defaults plus the source instrument group; changing a column via PICK
  updates it.
- **Note & scale picker:** the NOTE button opens a popup listing the active
  GRID's scale notes across two octaves (`scale_notes_in_two_octaves`) with key
  root (`scale_root`), scale index (`scale` into `JAM_SCALES`), octave pager and
  `AUTO`. Clicking the SCALE value box toggles a dropdown of all six scales
  (`GridNoteScaleMenu` / `GridNoteScaleSelect`, layout helpers
  `grid_note_scale_menu_rect`/`_hit`); hovering highlights a row, clicking
  chooses it, closes the dropdown and keeps the picker open with updated note
  tiles; `<`/`>` steppers remain available. Hovering a note auditions the active paint sound at that pitch;
  selecting a tile sets `App::grid_paint_note` and closes the picker. Explicit
  pitches make click semantics pitch-aware: same sound + different pitch
  repaints the note keeping velocity/FX, exact match selects/keeps the cell,
  and double-click clears it. `Some(NOTE_OFF)` paints a key-off cell (clears
  instrument/volume, keeps FX, renders a red `OFF` badge); painting a
  sound/note over OFF turns it back into a real note. Piano
  keys and ROOT-latch notes snap with `GridDevice::snap_note` when a
  non-chromatic scale is active. Scale root and scale persist per GRID in the
  optional trailing bytes of `GRID`/`GRDS` project chunks (older projects load
  with C Chromatic defaults).
- **FX Assist & display:** **FX** / `Shift+Enter` open the existing FX Assist
  dialog with `FxAssistState::grid = Some(GridFxContext { grid, page, col, step })`;
  `Apply Next` writes the current cell and advances the GRID cursor/dialog to
  the next step (wrapping pages). **Draft preview:** `Engine::play_fx_preview`
  loops the target row with an `FxPreview` cell override (non-destructive; the
  pattern is not modified) filtered to the target channel; an empty/effect-only
  cell previews with the GRID column root + default instrument (Pattern: C-4 +
  selected instrument). Effect/parameter changes call `fx_assist_refresh_preview`
  which updates the override live and extends a ~1.3 s auto-preview deadline
  (`fx_assist_auto_preview`, default on); `TEST`/`Space` toggles the continuous
  loop; `AUTO`/`A` toggles auto preview; closing/Apply/Apply Next/Clear/Esc
  stops the preview. `GridStepData` carries `effect`/`param` for on
  hits and effect-only off cells, so read/write, copy/cut/paste, rotate, flip,
  mirror and duplicate carry FX with hits. Cells with `effect`/`param` show a
  3-character code badge on lit and effect-only cells; the selected-cell info
  strip shows `STEP <note> FX <code> <name>` and the FX button highlights when
  the selected cell has an effect.
- **Steps:** 16 steps per page map to `page * 16 + step` pattern rows. Any real
  note in the column's channel cell is shown as a lit step regardless of its
  instrument (colored by its instrument slot). Clicking/space follows the paint
  click semantics above; drag paints a stroke; velocity and piano-note edits
  preserve the cell's existing instrument. Copy/cut/paste and rhythm transforms
  carry each hit's instrument with it; newly created hits (invert, random or
  Euclidean generators) use the column default instrument. All step edits are
  undoable.
- **Velocity:** each hit has a level 1..8 stored in the XM volume column
  (`0x10 + level*8`; level 8 is implicit `0` so default hits stay clean).
  `-`/`=` adjust the cursor step or every lit step in the selected block by one
  level. Bar width reflects the level; pitched cells also draw their note name.
  Velocity exports to XM as a volume column and converts to `Cxx` in MOD export
  when the effect column is free.
- **Notes & root notes:** piano keys write an absolute note (current octave,
  `[`/`]` changes it) into the cursor step and turn it on, preserving existing
  instrument/velocity/effect. `GridDevice::notes` stores one root/default note
  per column (`C-4` default), set by the **ROOT** latch (`GridColumnRoot`
  action, next piano key, Esc cancels); existing hits keep their notes. Root
  notes persist in the trailing `GRID`/`GRDS` project chunk (older projects
  decode as C-4). Toggling a pitched step off and on again uses the column root.
- **Beat selection & clipboard:** `Shift`+drag (or `Shift`+arrows) selects a
  page-local block without toggling steps. `Ctrl+C`/`Ctrl+X` store step data
  (`GridClip`: on/off, note, velocity level) and optionally clear source hits
  as one pattern undo step; `Ctrl+V` pastes at the cursor, and a plain click
  pastes anchored there (selection follows the pasted block). On steps write the
  copied note/velocity plus the destination column's default instrument
  (preserving destination effects); off steps clear note cells in the block.
  Paste clips to the current page and active grid's last column and records one
  `GRID paste` undo step when cells change. `Esc` clears the selection first;
  the clipboard persists and changing pages/GRID instruments clears selection.
- **Rhythm tools:** operations target the selected block, or the current column
  × valid page steps when there is no selection (`Ctrl+D` duplicates to the next
  page only). `Ctrl+Up`/`Ctrl+Down` call `rotate_area` (±1 step cyclic);
  `F` calls `flip_area`; `O` calls `invert_area`; `Ctrl+Left`/`Ctrl+Right` call
  `mirror_columns_area` (requires 2+ columns); `Ctrl+D` calls
  `copy_area_to_page` and switches to the next page with the pasted block
  selected. Each operation snapshots one pattern for undo, writes new hits with
  the column root note at full velocity, acts on all real notes in target
  channel cells, and reports its cell-count change in the status bar.
- **Generator dialog (`Ctrl+E`):** `GridGenState` captures the target GRID
  instrument, pattern, page, columns and step bounds when opened. Fields are
  selected with `Up`/`Down`/`Tab` and adjusted with `Left`/`Right`, `-`/`=`,
  `[`/`]`, or clickable `-`/`+` hotspots; `Enter`/APPLY runs it and `Esc`
  cancels. EUCLIDEAN uses `euclid_pattern(pulses, cycle, rotate)` tiled across
  target steps per column; RANDOM FILL lights each target cell with probability
  `density/8` using a seeded xorshift generator. One pattern undo step when
  cells change.
- **Column instruments:** the picker lists all 128 slots; applying a new default
  instrument remaps existing hits on that channel that used the old default and
  updates the GRID column without altering sidebar instrument groups or notes
  from other instruments.
- **Column extension/detach:** `append_column` uses the active palette paint
  instrument when one is selected (falling back to the tracker's selected
  instrument), clears `grid_sel`/`grid_clip`/drag state on success so stale
  coordinates cannot paste or highlight unrelated cells, and `remove_last_column`
  also clears selection and clipboard while keeping channel data. `+ COL`
  attaches the next channel after the span
  (existing channel data kept; new trailing channel added only past module end)
  and fails if that channel belongs to another GRID instrument. `- LAST` detaches
  the last column without deleting the channel or its data; detaching the final
  column removes the GRID instrument. No end-of-channel-list requirement.
- **Default kits:** five procedural drum kits and synthesis adapted from
  ShAIWhisperer's LoomTrak fork (MIT); generated instruments use free contiguous
  slots and are grouped in the sidebar under the kit name.
- **Persistence/export:** `.loomtrak` stores one GRID instrument in a trailing
  `GRID` chunk or multiple instruments in a trailing `GRDS` list chunk alongside
  `GRPS`/`IGRP`, including per-column root notes and optional per-GRID key/scale
  bytes (legacy chunks without scale bytes load as C Chromatic); XM/MOD export
  keeps the resulting channels, notes and velocity columns and drops the view
  binding. `--screen grid` opens the screen headlessly. Sanitize sorts grids by
  channel span and drops overlapping or invalid devices.

### Orders & song settings (`F12`)

| Input | Action |
|---|---|
| `Up`/`Down`, `PgUp`/`PgDn`, `Home`/`End` | Select order |
| `Ctrl+Up`/`Ctrl+Down` or `Up`/`Down` buttons | Move selected order earlier/later |
| `Left`/`Right` | Previous/next pattern assigned to the selected order |
| `Insert` / `Delete` | Add an order / remove the selected order |
| `Space` | Toggle play/pause |
| Mouse buttons | `+Ord`, `-Ord`, `Up`, `Down`, `New`, `Exp MOD`, `Exp WAV` (whole song), `Pat WAV`, `MIDI`, `ANALYZE`, `ROUTE`, pattern/rows steppers, speed/BPM/channels/restart steppers, engine toggle, transport |
| `MIDI` / `ANALYZE` / `ROUTE` buttons | Open the **Export MIDI** scope dialog (Song / Pattern / Selection) / **Mix Analysis** report (also `Ctrl+Shift+A`) / **Routing & Automation** modal |

The left list shows every order with its pattern number, pattern length and
non-empty event count; the playing order is highlighted red. On every screen
the deck **ORDER** panel spans the full right side of the deck as a compact
lane matrix: each row shows the order number plus per-channel cells matching
the Arranger (`Pxx` primary, `*Pxx` override, `OFF`). Six channels fit at once; wider
modules get an interactive horizontal scrollbar (and horizontal wheel scroll).
Left-click a lane cell to increase its pattern number (wrapping across
patterns), right-click to decrease it; lanes equal to the slot's primary
pattern canonicalize back to `Primary` and `OFF` enters the cycle at pattern 0
(forward) or the last pattern (backward). Lane edits are undoable. Click the
order gutter or use the wheel for quick selection/jumps; footer buttons `+`,
`-`, `N`, `P-`, `P+` add/remove orders, create a new pattern/order (opens it
in the Pattern editor outside GRID), and assign the previous/next pattern,
so the persistent sidebar is free for the **INSTRUMENTS** list, **MIXER** and
**INSPECTOR**. The sidebar mixer combines per-channel 0–200% volume readouts
and draggable bars (header `VOL`/`PAN`/`WID` buttons switch the strip between
volume, pan/balance 0–255 with 128 = centre, and stereo width 0–200% where 0%
= mono and 100% = normal), Mute/Solo buttons, VU meters, and a footer **MSTR**
strip for 0–200% master output. Stereo samples keep their L/R content:
channel pan (sample panning + pattern pan effects/envelopes + mixer pan) acts
as a stereo balance control (centre passes both sides, extremes fade the
opposite channel), width scales the mid/side side signal before pan, and mono
samples keep the equal-power pan law with width ignored. Default 100% master is
unity gain; values above 100%
boost quiet material while the transparent lookahead peak limiter protects the
output without waveshaping peaks below its ceiling (default -0.2 dBFS; presets
-1/-3/-6 dBFS in the Audio dialog). The clickable **AUDIO** strip between
Instruments and Mixer shows smoothed engine DSP load (render time vs. audio
buffer), the stereo peak measured *before* the limiter (peak-hold with slow
release and an 8 Hz display refresh), cumulative limiter-hit frames (`L`) and
hard-clip frames (`C`, counted when the limiter is bypassed), and opens the
**Audio Monitor & Limiter** dialog. The peak readout stays green while the
limiter protects the output, turns yellow when the limiter is bypassed, and
red only when hard clipping is counted. There you can toggle the
limiter, choose a ceiling preset, lower MSTR by 5% manually (no hidden
auto-gain), or reset both counters. Mixer and limiter state are stored per song
in `.loomtrak` (`MIXS` chunk) and apply to live playback, GUI/CLI renders and
MCP analysis; opening a song without `MIXS` resets to neutral defaults
(master/channel volume 100%, pan 128, width 100%, no mute/solo, limiter on at
the default ceiling).

![Audio Monitor & Limiter](../assets/screenshots/audio-monitor.png)

### Master FX Rack (`FX` button on sidebar `MSTR` strip)

![Master FX Rack](../assets/screenshots/master-fx.png)

Retro Send/Master FX bus placed immediately before the lookahead peak limiter
(zero audio-thread allocations, bypassed by default for bit-exact passthrough,
persisted in `.loomtrak` trailing chunk `MFX1`, and applied identically to live
playback, previews, and offline WAV export). Delay and reverb tails ring out
naturally after stopping.

| Module | Controls |
|---|---|
| **Global** | `FX: ON/OFF` bypass, 6 presets (`OFF`, `TAPE WARM`, `DUB ECHO`, `DARK HALL`, `CRUNCH BUS`, `ACID SPACE`), `Left`/`Right` or click/scroll select a knob, `L` arm MIDI learn, `U` clear mapping, `Space` play/pause, `Esc` cancel learn / close |
| **Drive / Crush** | `ON/OFF`, `DRIVE` (`0–100%`), `BITS` (`4–16 b`), `CRUSH` (`1–16x` sample-rate hold), `TONE` (`0–100%` LP warmth) |
| **Ping-Pong Delay** | `ON/OFF`, `SYNC`/`FREE` toggle, `TIME` (`1/16`, `1/8D`, `1/8`, `1/4`, `3/8`, `1/2` or `40–1500 ms`), `FEEDBK` (`0–92%`), `TONE` (HF damping), `MIX` |
| **Stereo Reverb** | `ON/OFF`, `SIZE` (`0–100%`), `DAMP` (`0–100%`), `PREDLY` (`0–80 ms`), `MIX` (`0–100%`) |

**MIDI learn:** the selected knob is highlighted with yellow corner marks and
the status line above the footer shows `SEL <knob>  MIDI: unbound` / `MIDI:
CHn CCnn` or `move a MIDI controller to learn`. Press `L` to arm learn; the
next incoming Control Change binds `(channel, controller) -> knob` without
moving the knob, and the mapping immediately drives that knob when the CC is
moved again (even with the Master FX dialog closed; learned CCs take priority
over Launchkey defaults). `U` clears all mappings for the selected knob.
Mappings persist in the `.loomtrak` `MIXR` chunk and are shown in
`get_routing` (MCP).

### Routing, send buses, ducking, automation & macros (`ROUTE` / `--dialog route`)

Opened from Orders `ROUTE` or `--dialog route` (alias `buses`, `automation`,
`macros` selects the tab). Four tabs switch with `1`–`4`, `Tab`/`Shift+Tab`,
or by clicking the tab buttons; every edit updates live audio immediately and
is one undo step.

| Tab | Controls |
|---|---|
| **CHANNELS** | Per-channel rotary knobs (2×3 rack, GRID knob style): `SEND A` (Delay bus) and `SEND B` (Reverb bus) 0–100%, low-pass `FILTER` (`0–100%`, `OPEN` = bypass), and sidechain `DUCK SOURCE` (a channel or `OFF`), `DUCK DEPTH` (0–100%) and `DUCK RELEASE` (10–2000 ms, exponential). Drag knobs vertically or scroll the wheel over them. Ducking re-triggers on any note-on of the source channel. `Up`/`Down` select a knob, `Left`/`Right` adjust (`Shift` bigger step), `PgUp`/`PgDn` change channel; channel rows are clickable. |
| **BUSES** | Shared wet-only **Delay** send (enable, SYNC/FREE, division `1/16`/`1/8D`/`1/8`/`1/4`/`3/8`/`1/2` or free 40–1500 ms, feedback 0–92%, tone, return level) and **Reverb** send (enable, size, damp, pre-delay, return level). `B` switches bus. Channels send post-fader (after channel volume/filter/duck); returns are added before Master FX and the lookahead limiter. |
| **AUTOMATION** | Song-timeline envelopes (`VOLUME` gain multiplier, `PAN` absolute channel pan, `FILTER` channel low-pass cutoff, `PWM` SID pulse width % override) on absolute song rows (sum of primary pattern rows of preceding order slots). Points are `(row, value 0–100)`; linear interpolation between, hold first/last value outside. `N` new lane, `Ins`/`A` add point at the edit row (Pattern cursor row, or playhead while playing), `Del`/`Backspace` delete point (removing the last point removes the lane), `X` delete lane, `Up`/`Down` select `CHANNEL`/`PARAMETER`/`POINT`/`ROW`/`VALUE`, `Left`/`Right` adjust (`Shift` coarse ±16 rows / ±10%), `PgUp`/`PgDn` switch lanes. |
| **MACROS** | Eight macros with value 0–100% and target kind (`NONE`, `MASTER FX` knobs 0–11, `SEND A`, `SEND B`, `CH FILTER`, `BUS RETURN` 0=Delay/1=Reverb, `DUCK DEPTH`) + target index. Value writes the target absolutely; changing kind/target re-applies the stored value. `Up`/`Down` macro, `Left`/`Right` value (`Shift` faster), `T`/`Shift+T` target kind, `[`/`]` target index, `L` MIDI learn for macro, `U` clear macro mappings. |

All routing state is stored in `.loomtrak` trailing chunk `MIXR` (omitted when
default: zero sends, open filters, ducking off, default bus settings, no
automation, neutral macros, empty MIDI map). Defaults are bit-exact with
earlier versions (`send_a = send_b = 0`, `FILTER = 100`, bus returns never
processed without a send or tail). XM/MOD export ignores routing extensions.

### Live MIDI CC mappings (`MIXR`)

Each mapping binds a MIDI channel (0–15) and controller (0–127) to either one
of the 12 Master FX knobs (`mfx:0..11`) or one of the 8 macros (`macro:0..7`).
Bindings are created by MIDI learn in the Master FX Rack or Routing → MACROS
tabs, persist in `.loomtrak`, and drive the target on every incoming CC even
while the Master FX dialog is closed. `get_routing` reports them; clearing a
target removes its mappings.

### Song Arranger (`ARRANGER` / `Ctrl+Shift+M`)

The Arranger screen is a bird’s-eye grid of **song slots** (rows, one per order)
against **channels** (8 columns at a time with the shared horizontal channel
scrollbar). Each cell is a channel lane and shows where that channel’s data
comes from in that slot:

- **`P00` (Primary, dim colored text)** — play this channel from the slot’s
  primary pattern (`orders[slot]`, still edited normally in the Pattern
  screen). Existing XM/MOD files start in this identity layout.
- **`*P03` (override, highlighted)** — borrow this channel column from source
  pattern `P03` (or any pattern). Edits to the source pattern immediately feed
  every lane that references it.
- **`OFF`** — silence this channel in this slot without touching any pattern.

This makes layering cheap: keep drums on Pattern 00 in channels 1–2 for the
whole song, override channels 3–7 with different lead/bass patterns in later
slots, or turn individual lanes off for a breakdown. The Pattern editor shows
`P03`/`OFF` badges in channel headers whenever the selected slot overrides a
lane, so it is clear that the displayed primary pattern is not what plays for
that lane.

**Grid controls**

| Input | Action |
|---|---|
| `Up`/`Down`, `PgUp`/`PgDn`, `Home`/`End` | Select song slot |
| `Left`/`Right`, `Tab` / `Shift+Tab` | Move the channel cursor across all channels |
| `Enter` or click a lane cell | Open **Lane Source** picker (Primary / OFF / any source pattern, with row/event counts) |
| `Delete` / `Backspace` | Reset the selected lane to Primary |
| `O` | Toggle the selected lane between OFF and Primary |
| `Insert` / `Ctrl+Delete` | Insert a slot (copies the current slot’s lanes) / remove the selected slot |
| `Ctrl+Up` / `Ctrl+Down` | Move the selected slot up/down |
| `U` or `To Pat` button | Materialize the resolved slot (primary + lane overrides) into a new unique pattern and clear that slot’s overrides |
| Mouse wheel | Scroll slots vertically; horizontal wheel/trackpad swipes scroll channels |
| Header buttons | `+Slot`, `-Slot`, `Up`, `Down`, `Pick`, `To Pat`, `Save Proj`; per-channel `ROUTE` (Routing for that channel) and `PAN` (quick pan popup: slider, L/C/R, −/+, Left/Right) |
| Channel flags | `A` = Send A, `B` = Send B, `F` = filter closed, `D` = ducking active |

**Playback resolves lanes per channel:** Song, pattern-from-cursor (`F7`), Live
Jam clips and offline WAV/CLI renders read `Primary`/`Pattern`/`OFF` per channel
while using the slot’s primary pattern length (shorter source lanes read as
empty rows; longer lanes are clipped to the slot length). Channel state,
effect memory, follows, jumps/breaks, mute/solo and FX Assist continue to work.

**Saving and compatibility**

- **Save Project** (`Ctrl+Shift+S`, Arranger `Save Proj`, or
  `--dialog project`) writes a native **`.loomtrak`** file containing the XM
  module data plus the arranger lane matrix, Pattern-editor channel groups
  (trailing `GRPS` chunk), sidebar instrument groups (trailing `IGRP` chunk)
  and optional GRID instruments (trailing `GRID` or `GRDS` chunk),
  routing/send buses/ducking/automation/macros/MIDI learn (trailing `MIXR`
  chunk), per-song mixer/limiter state (trailing `MIXS` chunk; omitted when
  neutral), Master FX (`MFX1`), exact stereo/long PCM (`STRS`), SID automation
  (`SIDA`/`SIDM`/`SIDR`) and Sound Lab recipes (`SNDG`). Open it with `F9`, the
  Open dialog (`.loomtrak` files are listed), the CLI, or pass it as a GUI
  argument.
  `Ctrl+S` quick-saves projects natively once the current path ends in
  `.loomtrak`. Legacy instrument-level SID patches are stored in a trailing
  `SIDI` chunk, while layer-format SID voices (including imported SID songs and
  SID layers added in F3/Sound Lab) are stored as editable `SNDG` generator
  recipes alongside Synth/Drum/FX layers, keeping their patches and
  `Yxx`/`Zxx` automation. Imported patterns also keep their hidden exact
  per-cell SID frequency/pulse automation in a trailing `SIDA` chunk, ring/sync
  source-oscillator frequencies in `SIDM`, and ADSR/control-register
  automation in `SIDR` (XM/MOD exports bake plain PCM without recipes).
- **Save XM** (`F10`) and **mod export** (`Ctrl+M` / `export-mod`) flatten
  arranger overrides into full patterns for each slot, deduplicating identical
  resolved patterns against existing patterns and each other; orders are
  remapped. A status message notes that the arranger was flattened. If
  flattening would exceed the 256-pattern XM limit, saving fails with a clear
  message suggesting a `.loomtrak` project. Both legacy formats downmix stereo
  samples to mono and truncate samples longer than 131,070 frames; LoomTrak
  warns before an XM save drops or truncates such data, and `.loomtrak` keeps
  the exact audio (`STRS` chunk).
- **Opening XM/MOD** creates the identity layout (no arranger layer). The
  Pattern screen always edits the selected slot’s primary pattern; use *To Pat*
  to bake a mixed slot into a new editable pattern.
- Arranger lane overrides, materialize (`To Pat`), order edits and song-setting
  changes are undoable through the global Undo/Redo history (`Ctrl+Z` /
  `Ctrl+Y` / buttons in the sidebar Inspector).
- **External audio drops (WAV, MP3, FLAC):** dropping `.wav`/`.wave`, `.mp3`
  or `.flac` files, or a folder containing supported audio files, onto the
  window calls `App::handle_dropped_files`. Decoding goes through
  `audiofile::load_audio_file`: WAV uses the local RIFF parser, MP3 uses
  pure-Rust `sori-mp3-dec` (MPEG Layer III, ID3/APE tags skipped, LAME gapless
  trim), and FLAC uses pure-Rust `claxon` (optional leading ID3v2 skipped).
  Stereo files import as interleaved `Storage::InterleavedStereo` PCM (L/R
  untouched; mono files stay `Storage::Mono`) with no internal frame cap;
  XM/MOD exports truncate samples longer than `EXPORT_MAX_SAMPLE_FRAMES`
  (131,070 frames) and `.loomtrak` keeps the full audio in its `STRS` chunk. The
  selected slot is filled first when it is unused; remaining files take free
  slots in order, each becoming a one-sample instrument mapped across all notes
  and named from the file stem (`audio_to_sample`). A multi-file drop first
  shows `Dialog::DropImport` with SEPARATELY (`S`/Enter), GROUPED (`G`) and
  CANCEL (`Esc`) choices: grouped imports also create a sidebar instrument group
  named after the source folder when contiguous free slots are available.
  The batch is one undo step (`import audio instrument(s)`). Unsupported/corrupt
  files, unsupported channel counts
  and empty audio are reported in a message dialog. Sample PCM is copied into
  the module, so `.loomtrak` projects (stereo samples and samples longer than
  the XM export limit are stored losslessly in the `STRS` chunk; XM exports
  downmix stereo and truncate long samples) are self-contained with
  no external sample paths. The sample Import browser (Ctrl+I / Import... / Add
  Instrument) lists the same `.wav`/`.wave`/`.mp3`/`.flac` formats; click
  selects, Ctrl-click toggles, Shift-click ranges, Space toggles, Ctrl+A marks
  all, and Enter/Import imports marked files. Add Instrument import creates one
  new instrument per file and its `GROUP IMPORTED` toggle (`G`) creates a
  sidebar instrument group named after the folder when contiguous free slots
  are available (one undo step; otherwise a notice is shown). Platform backends:
  Linux X11 uses an InputOnly XDND overlay child window (`XdndAware` v5) and
  registers it as the top-level window's `XdndProxy`, so GTK/Nemo and Qt
  file managers (which ignore `InputOnly` children during target discovery)
  forward drops through the proxy; Windows subclasses the minifb window proc
  with `DragAcceptFiles` / `WM_DROPFILES`; macOS registers the view hierarchy
  for Cocoa file drops and reads file URLs. Wayland-native minifb sessions currently have no external
  drop hook (X11/XWayland works).

### Live Jam (`Ctrl+J` / `JAM` tab)

- **Top performance strip:** `CLIPS`/`STEMS` (`Tab`), Launch Quantize
  `Q:PAT`/`16r`/`32r`/`NOW` (`Shift+Q`), `LOOP`/`SEQ` auto-chain (`Shift+C`),
  and Capture Performance `CAP` (`Shift+R`) + `APPLY` (`Shift+A`) / `CLR`.
  In `STEMS` mode, `ALL ON` clears all channel mutes/solos.
- **Clips grid (`CLIPS`):** up to 40 colour-coded clips per page (4×10), one
  per order/arranger slot, with left pattern-colour bar, `*` override badge,
  active-channel dot strip, live horizontal progress bar (`PLAY XX/YY`), and
  `NEXT IN Xr` quantize countdown.
  - **Click** a clip: if stopped, starts immediately; if playing, queues it for
    the active quantize boundary (`PAT`/`16r`/`32r`/`NOW`).
  - **Shift+click** or `Shift+Enter`: launches immediately.
  - **`Ctrl+1–0`**: queues clips 01–10 on the current page (`Ctrl+Shift+1–0`
    launches immediately), leaving the full two-octave piano keyboard intact.
- **Stems matrix (`STEMS`, `Tab`):** scene × channel live mute/launch matrix
  (8 visible channels, horizontal `Left`/`Right` or `Shift+wheel`, vertical
  wheel). Click `SCENE` gutter to queue/launch a scene; click `CHxx` headers
  or stem cells on the playing scene to mute/unmute live with VU indicators.
- **Right panel & Scale Pads:** `PLAY`/`STOP`, `PAGE n/m`, `NEXT` with
  countdown, `LOCK`/`ROOT`/scale popup (all 16 built-in + custom song
  scales), `NOTE` readout, and a dynamic **`SCALE PADS N`** / **`FREE PADS
  12`** strip matching the exact note count of the selected scale (12 / 8 / 7 /
  6 / 5 / custom). Piano keys
  (`Z S X D C V G B H N J M`, `Q 2 W 3 E R 5 T 6 Y 7 U`) remain active.
- **Capture Performance:** armed `CAP` records every launched clip via
  wait-free `jam_launch_seq` telemetry (without mutating orders mid-set);
  `APPLY` replaces song orders with the captured sequence (preserving lane
  overrides, undoable).

![Live Jam clip launcher](../assets/screenshots/jam.png)

## Colour themes

LoomTrak ships nine built-in palette presets. The default **Classic VGA**
bypasses remapping entirely, so its pixels, screenshots and golden hashes are
unchanged. The other eight presets apply a fast 5-bit colour-LUT remap to the
rendered frame while preserving relative brightness and keeping functional
accents (EDIT yellow/amber, REC red, limiter/VU colours) distinguishable.

| Preset | `--theme` slug | Notes |
|---|---|---|
| Classic VGA | `classic-vga` | Default original LoomTrak palette (aliases `vga`, `classic`, `default`) |
| Green Phosphor | `green-phosphor` | Green monochrome-style ramp, warm yellow accent and red warnings (alias `green`) |
| Amber Phosphor | `amber-phosphor` | Amber ramp, cream accents and red warnings (alias `amber`) |
| Cobalt | `cobalt` | Bright saturated blue/cyan palette (aliases `blue`, `brightblue`) |
| Royal Blue | `royal-blue` | Brighter royal-blue palette (aliases `royal`, `royalblue`) |
| Graphite Orange | `graphite-orange` | Dark slate/grey with orange highlights (aliases `graphite`, `orange`) |
| Steel Teal | `steel-teal` | Slate-blue panels with cyan/green accents (aliases `steel`, `teal`) |
| Lagoon | `lagoon` | Teal-blue panels with aqua/green highlights (aliases `aqua`) |
| High Contrast | `high-contrast` | High-contrast colorblind-safe palette (aliases `hc`, `contrast`, `accessible`) |

- Click the top-bar **THEME** button just before `? F1` to open a dropdown
  listing all nine presets below the button (current preset marked `*`, hover
  highlight, click or `Up`/`Down` + `Enter` selects, `Esc` or clicking outside
  closes). `Ctrl+Shift+T` still cycles presets quickly from any screen; the
  status bar shows the new preset name. Interactive changes are
  persisted immediately to a per-user config file (Linux
  `$XDG_CONFIG_HOME/loomtrak/theme` or `~/.config/loomtrak/theme`, macOS
  `~/Library/Application Support/loomtrak/theme`, Windows
  `%APPDATA%\loomtrak\theme`) and restored at the next interactive launch.
- `--theme NAME` selects a preset for the current launch (GUI or
  `--screenshot`); headless screenshots ignore the saved preference unless
  `--theme` is passed, so documentation renders stay deterministic.
- **Original palettes:** these presets are original colour interpretations with
  neutral descriptive names. No logos, icons, fonts, artwork or UI layouts are
  copied; LoomTrak is independent of any classic hardware or tracker rights
  holders. See [Project & License](PROJECT_AND_LICENSE.md).

![LoomTrak colour theme presets](../assets/screenshots/themes.png)

*Nine presets (3×3 grid) — top row: Classic VGA, Green Phosphor, Amber Phosphor;
middle row: Cobalt, Royal Blue, Graphite Orange; bottom row: Steel Teal, Lagoon, High Contrast.*

## Supported effects

| Effect | Meaning |
|---|---|
| `0xy` | Arpeggio (x, y semitone offsets) |
| `1xx` / `2xx` | Portamento up / down |
| `3xx` | Tone portamento (with memory) |
| `4xy` | Vibrato (speed x, depth y) |
| `5xy` | Tone portamento + volume slide |
| `6xy` | Vibrato + volume slide |
| `7xy` | Tremolo |
| `8xx` | Set panning (0–255) |
| `9xx` | Sample offset (xx × 256 frames, with memory) |
| `Axy` | Volume slide |
| `Bxx` | Position jump (order xx; out-of-range wraps to order 0) |
| `Cxx` | Set volume (0–64) |
| `Dxx` | Pattern break (decimal-coded row, `00`–`63`) |
| `Exy` | Extended: `E1x`/`E2x` fine portamento, `E3x` glissando, `E4x` vibrato waveform, `E5x` set finetune, `E6x` pattern loop, `E7x` tremolo waveform, `E8x` set panning, `E9x` retrigger, `EAx`/`EBx` fine volume slide, `ECx` note cut, `EDx` note delay, `EEx` pattern delay |
| `Fxx` | Set speed (`01`–`1F`) or BPM (`20`–`FF`) |
| `Gxx` | Set global volume (0–64) |
| `Hxy` | Global volume slide |
| `Kxx` | Key off (at tick `xx & 31`; `K00` at tick 0) |
| `Lxx` | Set envelope position |
| `Pxy` | Panning slide |
| `Rxy` | Multi-retrigger (speed x, volume modifier y) |
| `Txy` | Tremor |
| `Xxy` | Extra fine portamento (`X1x` up, `X2x` down) |
| `Yxx` | *LoomTrak-only SID automation:* live SID voice pulse width `xx%` (`FF` restores the patch); stored in `.loomtrak`, baked to the patch in XM/MOD export |
| `Zxx` | *LoomTrak-only SID automation:* live SID filter cutoff `xx × 8` (`FF` restores the patch); stored in `.loomtrak`, cleared in standard XM/MOD export |

Notable FT2 behaviors reproduced: effect-parameter memory, pattern-loop row
bookkeeping, pattern-delay repeats without re-reading notes, note delay/cut
tick timing, retrigger counting, key-off handling, envelope sustain/loop
initialization, and linear vs. Amiga period tables with 96-note × 16-finetune
resolution. The mixer uses 4-point cubic interpolation; mono samples use
constant-power panning while stereo samples combine L/R with a mid/side width
control (0–200%) and stereo balance pan, then feed a transparent stereo-linked
lookahead peak limiter: signals below its
ceiling (default 0.98, configurable from -0.2 to -6 dBFS in the Audio dialog)
stay fully linear, and over-ceiling peaks are turned down smoothly over a 2 ms
lookahead with an 80 ms release instead of being waveshaped. This keeps busy
multi-channel tracker mixes clean while still preventing hard clipping. The
sidebar **AUDIO** strip and the **Audio Monitor & Limiter** dialog report DSP
load, pre-limiter peak and limiter/clip frame counters; bypassing the limiter
hard-clamps at 0 dBFS and increments the hard-clip counter.
User master gain (0–200%, default 100% = unity) and per-channel faders
(0–200%, default 100%) multiply on top of XM sample, volume column and
global-volume levels without modifying pattern data.

## ProTracker MOD support

`.mod` files with the classic 31-sample ProTracker layout load directly through
`loomtrak file.mod`, `F9` in the GUI, `loomtrak info file.mod`, or
`loomtrak render file.mod`. The loader handles:

- **Signatures:** `M.K.`, `M!K!`, `4CHN`, `FLT4` (4 channels), `6CHN` (6),
  `8CHN`/`OCTA` (8), `5CHN`–`9CHN` and `10CH`–`32CH`/`32CN` extended counts.
- **Sample layout:** all 31 sample headers are read up front; signed 8-bit
  sample data is decoded to normalized mono floats, loop start/length words are
  converted to frames (loops of one word or less are ignored as in ProTracker),
  and the finetune nibble and default volume are preserved. Each MOD sample
  becomes instrument 1–31 with one sample mapped to all 96 notes.
- **Pattern/sample placement:** MOD has no pattern-count field. The loader
  derives the sample-data offset from the file length and the total sample
  header sizes, so files with extra unreferenced patterns stored before the
  sample data (for example *Crystals*) still decode their samples correctly; it
  falls back to highest-order + 1 for unusual or truncated files.
- **Effects:** `0`–`F` map onto the XM replayer: arpeggio, portamento up/down,
  tone portamento, vibrato, tone-porta + volume slide, vibrato + volume slide,
  tremolo, set panning (`8xx` and `E8x`), sample offset, volume slide, position
  jump (`Bxx`), set volume (`Cxx`), pattern break (`Dxx`, BCD preserved),
  extended effects (`E1x`/`E2x` fine portamento, `E3x` glissando, `E4x` vibrato
  waveform, `E5x` set finetune, `E6x` pattern loop, `E7x` tremolo waveform,
  `E9x` retrigger, `EAx`/`EBx` fine volume slide, `ECx` note cut, `EDx` note
  delay, `EEx` pattern delay) and `Fxx` speed/BPM. `Bxx` combines with `Dxx` on
  another channel even when the break sits on a lower-numbered channel, and
  out-of-range `Bxx` wraps to order 0 as in ProTracker.
- **Playback mode:** imported MODs use the ProTracker/Amiga period engine, 6
  ticks/row and 125 BPM unless pattern `Fxx` commands change them. `F5`/`F6`/
  `F7`/Jam and `loomtrak render` play all channels through the same mixer,
  envelopes and effects as XM modules.

Not supported: 15-sample Soundtracker `.mod` files, Startrekker `FLT8`
split-pattern files, and compressed/compacted MOD variants.

### MIDI export (Song / Pattern / Selection)

Use **`MIDI`** on the Orders screen (or `--dialog midi`) to open the **EXPORT MIDI** scope dialog, choose a scope, and press `Enter` to pick a `.mid` filename in the file browser. The exporter writes a deterministic Standard MIDI File (SMF type 1, 96 PPQ):

- **Song** — the complete order list with Arranger lane overrides flattened exactly like XM/Mod export; one marker per order (`ORD nn PAT nn`).
- **Pattern** — the current Pattern-window target from row 0 (`<song>_Pxx.mid`).
- **Selection** — a Pattern block selection; its rows are compacted to start at row 0 and only the selected channels become tracks (`<song>_SEL.mid`).
- **CURRENT CHANNEL ONLY** (`C` in the dialog) — for Song/Pattern scopes, exports only the Pattern cursor channel (ignored for Selection).

Timing maps exactly: one row = `speed * 4` MIDI ticks (24 tracker ticks per quarter note at `2.5/BPM` seconds per tick); tempo comes from the song BPM. Up to 16 active channels each get their own track (track 1 is the tempo/marker conductor track) with a starting Program Change (`instrument - 1`), CC7 volume from the volume column, `8xx` pan mapped to CC10, `EDx` note-delay timing, track name from the first instrument used, and note on/off pairs (monophonic per tracker channel). MIDI export never pushes undo. Tempo changes, `Bxx`/`Dxx` jumps/breaks and other tracker FX (volume slides, `Cxx`, portamento, vibrato, arpeggio) are not baked into the timeline. The MCP `export_midi` tool shares the exact same engine and also accepts `scope`, `pattern`, `row_start`, `row_end`, `channels` and `bpm` arguments.

### Mix Analysis report (Orders `ANALYZE` / `Ctrl+Shift+A`)

The read-only **MIX ANALYSIS** dialog (also `--dialog analysis`) renders the song offline through the real engine using the current mixer snapshot and limiter state. Six tabs (`Left`/`Right`, `Tab`, or `1`–`6`; click too) show deterministic measurements plus actionable `FEEDBACK` objects (severity/code/message/suggestion):

- **MIX** — peak, true peak, RMS/crest, K-weighted LUFS (integrated/momentary/short-term max), DC, stereo correlation/width/balance, clipping/limiter summary, 10-band spectrum, centroid/rolloff/flatness and feedback.
- **SPECTRUM** — 10 mix bands (dBFS / %), 30 third-octave bands, top 5 spectral peaks, centroid, 85% rolloff and flatness.
- **MASKING** — isolated pre-master channel stems (Master FX/limiter off, faders/pan/width kept), per-channel loudness/centroid/band profile and pairwise overlap/conflict/level-gap pairs.
- **CLIPPING** — heard output clip samples/events and limiter hits, plus a limiter-bypass pass with raw hard-clip frames and clip events (start/duration/peak/channels).
- **STEMS** — master as heard vs direct pre-master vs sum of channel stems; checks stems sum linearly, measures Master FX/limiter contribution and lists each stem's energy share.
- **ARRANGE** — per-order pattern/rows/timing, measured energy/peak/LUFS, notes/active channels, channel coverage, unused patterns, dynamic arc and structural feedback.

`R` recomputes the active tab after edits or mixer changes; `Up`/`Down`, `PgUp`/`PgDn`, `Home`/`End` or the mouse wheel scroll the report. Analysis never edits the song or undo history. The MCP analysis tools (`analyze_mix`, `analyze_spectrum`, `analyze_masking`, `analyze_clipping`, `compare_stems`, `analyze_arrangement`) return the same JSON facts and feedback; `analyze_composition` (alias `critique_song`) adds a symbolic composition scorecard and musical issues (key fit, looped-note bleed, register overlap, density, arrangement contrast, dynamics).

### ProTracker MOD export

LoomTrak can also write 4-channel, 31-sample `.mod` files (`M.K.`), from the
GUI (`Ctrl+M`, *Orders → Exp MOD*), or CLI:

```bash
./target/release/loomtrak export-mod module.xm -o module.mod
```

Because MOD is much more limited than XM, the exporter is deliberately
loss-aware and reports every conversion it made:

- Channels 5+ are omitted; only channels 1–4 are exported.
- Orders are truncated to 128 and patterns remapped densely in order of first
  use; patterns are padded/truncated to the 64-row MOD layout.
- Each distinct (instrument, sample) pair used by exported cells becomes a MOD
  sample slot (up to 31; exceeding this is an error, not silent truncation).
- Notes are folded by octaves into MOD's three-octave range (`C-1`–`B-3` in
  ProTracker naming / `C-2`–`B-4` in LoomTrak terms); a warning is shown when
  folding occurs.
- Samples become signed 8-bit mono (stereo samples are downmixed to mono with a
  warning); lengths are rounded to whole words, longer
  samples are truncated, ping-pong loops become forward loops, panning is reset
  to center, and finetune is rounded to 1/8-semitone steps.
- Instrument envelopes, fadeout and per-channel panning are not represented.
- Volume-column set-volume, slides, panning and tone portamento are moved into
  the effect column when it is free; otherwise they are dropped with a warning.
  Unsupported XM effects (`K`, `L`, `P`, `R`, `T`, `X`, BPM changes via `Fxx >=
  20`, key-off) are dropped and listed in the report.
- Export notes appear in a GUI dialog or on stderr from the CLI, and the written
  MOD is validated by the round-trip test suite and decodable by libopenmpt.

## S3M and IT import

Scream Tracker 3 (`.s3m`) and Impulse Tracker (`.it`) modules open everywhere
a module can be opened: `loomtrak song.s3m`, `F9` in the GUI (the Open dialog
lists `.xm`, `.mod`, `.s3m`, `.it`, `.sid` and `.loomtrak`), `loomtrak info`,
`loomtrak render` and `loomtrak export-mod`. The file type is detected from its
content (`SCRM` at offset 0x2C for S3M, `IMPM` at offset 0 for IT, `PSID` /
`RSID` at offset 0 for SID files), not only the extension.

LoomTrak's replayer is FastTracker II-style, so S3M/IT songs are **converted
into the XM song model on load** (like MODs). After loading, the song plays,
edits and renders like any XM, and it **saves as XM** (or as a `.loomtrak`
project). Quick save (`Ctrl+S`) never writes XM data over the original
`.s3m`/`.it`/`.mod` file: it opens *Save XM* with `<name>.xm` in the same
folder instead. Song Info shows the source format (*Scream Tracker 3 S3M* /
*Impulse Tracker IT*), the Author/Tracker field reads `S3M import` / `IT
import`, a **NOTES (n)** button opens the in-app **IMPORT NOTES** dialog, and
`loomtrak info` prints the same list of **import notes** describing every
lossy conversion that was made. Like other players, LoomTrak keeps a song
whose sample data is cut off by the end of the file (the sample is shortened)
or whose compressed sample is damaged (that sample is left silent); both are
listed as import notes. Files with broken headers or pattern data are rejected
with an error.

![Import Notes dialog](../assets/screenshots/import-notes.png)

### What is read

**S3M:** song name, order list (`+++` markers skipped, stops at `---`), initial
speed, tempo and global volume, stereo/mono flag, channel settings (disabled
channels are dropped; only channels that carry pattern data are kept and
compacted, rounded up to an even count) and the default channel pan table,
PCM instruments (8/16-bit, signed/unsigned per the file-format field, stereo
mixed down to mono, forward loops, default volume, C2Spd), packed 64-row
patterns with notes, note cuts, instruments, volumes and effects.

**IT:** song name, order list, initial speed/tempo/global volume, linear/Amiga
slide flag, stereo flag, channel panning (surround → centre; muted channels
dropped; more than 32 used channels keeps the first 32), sample mode and
instrument mode, IT 2.x and old IT 1.x instrument headers, the 120-key
note→sample table, volume and panning envelopes (loop and sustain), fadeout,
auto-vibrato, IT samples (8/16-bit, signed/unsigned, big-endian, delta,
**IT 2.14 and IT 2.15 compressed** 8- and 16-bit samples, stereo samples kept
as interleaved stereo, forward/ping-pong loops, sustain loops, C5Speed, default volume/pan, sample and
instrument global volume) and packed patterns of any row count up to 1024,
including the volume column.

### Effect conversion

| S3M / IT | Becomes (XM) | Notes |
| --- | --- | --- |
| `Axx` speed | `Fxx` | capped at 31 |
| `Bxx` jump | `Bxx` | |
| `Cxx` break | `Dxx` | S3M row is BCD, IT row is decimal; rows > 63 break to row 0 |
| `Dxy` volume slide | `Axy`, `EAx` / `EBx` | `DxF` / `DFx` fine slides become `EAx` / `EBx` |
| `Exx` / `Fxx` portamento | `2xx` / `1xx`, `E2x` / `E1x`, `X2x` / `X1x` | `EFx` fine, `EEx` extra fine |
| `Gxx` tone portamento | `3xx` | |
| `Hxy` / `Uxy` vibrato | `4xy` | `U` (fine) is ¼ depth, rounded; IT without *Old Effects* is ½ depth |
| `Ixy` tremor | `Txy` | on/off times shifted by one tick (XM counts x+1/y+1) |
| `Jxy` arpeggio | `0xy` | |
| `Kxy` / `Lxy` | `6xy` / `5xy` | fine slide variants become `400`/`300` + volume-column fine slide |
| `Oxx` offset | `9xx` | |
| `Pxy` (IT) pan slide | `Pxy` | nibbles swapped and scaled; fine pan slides dropped |
| `Qxy` retrigger | `Rxy` | |
| `Rxy` tremolo | `7xy` | |
| `S1x` `S2x` `S3x` `S4x` | `E3x` `E5x` `E4x` `E7x` | |
| `S8x` pan | `8xx` | `x × 17` |
| `SBx` `SCx` `SDx` `SEx` | `E6x` `ECx` `EDx` `EEx` | |
| `Txx` tempo (≥ 0x20) | `Fxx` | IT tempo slides `T0x`/`T1x` dropped |
| `Vxx` global volume | `Gxx` | IT 0–128 halved |
| `Wxy` (IT) global vol slide | `Hxy` | halved; fine variants dropped |
| `Xxx` pan | `8xx` | S3M `X00`–`X80` doubled, `XA4` surround → centre |
| note cut `^^^` | `EC0` | or volume 0 / key off when the effect column is busy |
| IT note off / note fade | key off | |

IT volume column: volume, fine and normal volume slides, panning and vibrato
depth map to the XM volume column; pitch slides (`e`/`f`) and tone portamento
(`g`) move to the effect column when it is free (tone portamento otherwise
falls back to the coarser XM volume-column `Fx`).

### What is approximated

- **Effect memory.** ST3 shares one "last parameter" per channel, IT shares
  memory between `D`/`K`/`L`, `E`/`F` and `H`/`U`; XM keeps separate memories.
  Zero parameters (`D00`, `E00`, `F00`, `J00`, `K00`, `I00`, `H00`, …) are
  resolved at load time by walking each pattern channel top to bottom. Memory
  is reset at every pattern start, so a zero parameter that relies on a
  previous pattern falls back to XM's own memory.
- **Channel default panning.** XM has no per-channel pan (a sample's pan is
  applied whenever an instrument is triggered), so the S3M/IT channel pan is
  written as a volume-column `Px` (16 steps) — or `8xx` when the volume column
  is busy — on rows that trigger an instrument without its own default pan.
  Pan changes made by effects are tracked only within the same pattern.
- **Initial global volume** becomes `Gxx` on row 0 of the first pattern in the
  order list (when an effect slot is free).
- **C2Spd / C5Speed** become an XM relative note + finetune (1/128 semitone).
- **IT instruments:** per-key transposition in the note→sample table is kept by
  giving each (sample, transpose) pair its own sample slot while the
  instrument needs at most 16 slots, and dropped otherwise; keys mapped to no
  sample play an empty (silent) slot. Envelopes with more than 12 nodes are
  reduced to the 12 most significant ones (loop and sustain nodes kept); an
  IT sustain *loop* becomes an XM sustain point at its start. Fadeout is scaled
  ×32 (capped at XM's 0xFFF). Instruments with fadeout but no volume envelope
  get a flat sustained envelope so key off fades instead of cutting.
- **Volumes:** IT sample and instrument global volume are folded into the
  sample data. Channel volume (`Mxx`/`Nxy`, channel volume table), mix volume
  and pan separation are ignored.
- **Samples:** stereo samples stay interleaved stereo PCM; an IT sustain loop is used
  as the normal loop when there is no normal loop (it then keeps looping after
  key off). Samples are not truncated on import (XM/MOD exports truncate at
  131,070 frames).
- **Fast volume slides** (ST3 3.00 / S3M flag 0x40) are converted as normal
  slides; IT `Hxy`/`Rxy` depth scaling and auto-vibrato sweep are approximate.

### Not supported

Adlib/OPL FM instruments in S3M (kept as named, empty placeholder
instruments), packed (ADPCM) S3M samples, IT new-note actions / duplicate
checks, pitch and filter envelopes, resonant filters and MIDI macros (`Zxx`,
`S9x`), panbrello (`Yxy`, `S5x`), random volume/pan variation, high sample
offset (`SAx`), fine pattern delay (`S6x`), `S7x` envelope/NNA controls, tempo
slides, and the IT song message (the XM model has no comment field). Each
dropped feature is listed in the import notes.

## SID (PSID) import

Commodore 64 `.sid` files can be imported from the **IMPORT SID...** (`D`)
button in the song-title dialog, from **F9** / **OPEN...** (`.sid` files are
listed), from the CLI (`loomtrak song.sid`, `loomtrak info song.sid`,
`loomtrak render song.sid`, `loomtrak export-mod song.sid`), or by passing the
file as a GUI argument. PSID files are detected by their `PSID` magic (RSID by
`RSID`).

LoomTrak contains a compact 6502 emulator used only for PSID player code. On
load it loads the C64 image, calls the PSID `init` routine with the selected
subtune (the PSID `startSong`, 1-based), then calls the `play` routine at the
native frame rate (50 Hz PAL / 60 Hz NTSC, or the CIA 60 Hz speed bit when
set). Each frame captures the 25 SID registers (`$D400`–`$D418`) and the
capture stops when the player state repeats exactly, when the musical SID
register stream repeats (ignoring pulse-width phase, verified over a long
stretch so repeated song sections are not mistaken for the loop), or after
14 minutes. The capture is converted into a normal LoomTrak module:

- **3 SID voices → 3 tracker channels** with `speed = 1`; row rate equals the
  SID frame rate (`BPM 125` for 50 Hz PAL, `BPM 150` for 60 Hz NTSC). Each
  captured frame becomes one pattern row. Patterns are 64 rows high by default;
  long tunes automatically use taller patterns (128, 256, … up to 1024 rows)
  so they fit within the 256-pattern limit without truncation.
  The generated SID patch instruments are placed in slots 01+ and grouped into
  one sidebar instrument group named after the SID title (up to 20 chars).
- **Instruments** are created on demand for each distinct waveform/ADSR/filter
  combination as normal layer-format instruments holding one live **CHIPTUNE/SID** layer (a `Sample.generator` Sound Lab recipe, editable in F3/Sound Lab; 16 baked multisamples are generated lazily on XM export). The PSID clock/model flags select 6581/8580
  and PAL/NTSC; the PSID name and author populate Song Info.
- **Notes** are emitted on gate transitions and semitone changes for display
  and editing. Pitch changes while the SID gate stays high are imported as
  legato note updates (no instrument column) so the live SID voice changes
  frequency without restarting its ADSR/oscillator phase; gate-off/on
  transitions retrigger. Waveform/sync/ring changes while a gate is held never
  emit a new instrument/note cell (which would wrongly retrigger ADSR); they
  are applied through hidden register automation. The importer also stores the
  captured 16-bit SID frequency and 12-bit pulse-width registers per row/voice
  as hidden per-cell automation (persisted in the `.loomtrak` `SIDA` chunk),
  plus captured ADSR bytes and CONTROL waveform/sync/ring/test bits in `SIDR`,
  so fractional arpeggios, pitch bends, PWM, mid-note waveform/envelope
  changes and release-tail choking play back with exact SID register precision.
  SID master volume maps to the channel volume column (with a headroom trim so
  three live voices mix cleanly).
- **Dynamic pulse width and filter cutoff** also appear as `.loomtrak`-only
  `Yxx` (`FX_SID_PW`) and `Zxx` (`FX_SID_CUTOFF`) automation on the affected
  voice channels for editing/fallback. Filter mode/resonance are baked into the
  instrument patch. Waveform, sync/ring, ADSR and pulse/frequency registers
  are replayed from hidden per-row automation, including zero-valued registers
  and mid-note/release changes.
- **Ring modulation and oscillator sync:** control-register ring/sync bits are
  captured into each voice's SID patch and reserved through hidden control
  automation, and the captured frequency of the source oscillator (SID cyclic
  routing: voice 1←3, 2←1, 3←2) is stored every row as hidden modulator
  automation in the `.loomtrak` `SIDM` chunk (including zero frequencies). Each
  live SID voice runs its own internal modulator oscillator (voice 3 of its
  `sidera` chip, muted from the audio mix) at that captured frequency; Sound
  Lab exposes matching **Ring Mod**, **Sync** and **Mod Pitch** controls
  (semitone offset) for hand-designed patches. Ring modulation affects the
  triangle waveform, as on real SID hardware.
- **Voice continuity:** SID oscillators keep running silently during rests,
  releases and pre-first-note automation (including hidden row automation
  before a channel's first tracked note), so oscillator/modulator phase and
  filter state stay continuous like real SID hardware and do not change when
  replaying a pattern. Gate retriggers and timbre changes reuse the existing
  live SID voice/chip state, avoiding clicks from recreating a fresh chip per
  note.

### What is approximated

- Subtune selection uses the PSID header's `startSong`; use another subtune by
  editing/re-encoding the PSID header or capturing with the library API.
- Tracker notes are rounded to semitones (C-0..B-7) for display/editing, but
  imported rows carry hidden exact SID frequency/pulse-width automation so
  fractional arpeggios and slides keep their original tuning in live/WAV
  playback and `.loomtrak` projects; XM/MOD exports use the rounded notes and
  baked samples. Editing a cell by hand clears its hidden automation.
- One SID voice maps to one live SID instrument with its own filter instance;
  the real chip's shared filter and voice routing are approximated per voice.
- Ring modulation and oscillator sync are modelled per voice against an
  internal modulator oscillator. Imported songs get the source oscillator's
  captured frequency per row, but because the source voice plays on another
  independent tracker channel, the modulator oscillator phase is not shared
  with the original coupled 3-voice chip; timbre and modulation rate match
  closely while exact phase relationships remain approximate.
- Test-bit timing is not exposed by the Sound Lab patch model, and combined
  waveforms follow `sidera`'s 6581/8580 modelling rather than every analog
  revision quirk. Classic SID players that use undocumented 6502 opcodes not
  implemented by the compact core may fail or play inaccurately. Unsupported
  players return a clear load error.
- **RSID** files are rejected because they require the copyrighted C64
  KERNAL/BASIC ROMs.
- **Exports:** `.loomtrak` keeps imported SID voices as layer recipes (`SNDG`)
  plus `Yxx`/`Zxx` and hidden automation; XM export bakes 16 multisamples per
  single-SID instrument and strips the SID-only effects; MOD export bakes one
  C-4 sample per instrument and reports the approximation.
  Conversion details (subtune count, approximation notes) appear in Song Info
  → **NOTES** and in `loomtrak info` output.

## Testing and verification

```bash
cargo test                 # 594 tests: 366 library unit + 228 UI integration
cargo build --release
```

The suite covers the XM/MOD/WAV parsers, WAV/MP3/FLAC audio import decoding (generated MP3 and FLAC fixtures, ID3-tagged FLAC, corrupt audio rejection), multi-select/grouped import-browser flows and drop prompt, S3M/IT import (synthetic S3M and IT files), SID import (PSID header/capture, 6502 player emulation, waveform/filter mapping, engine rendering, `.loomtrak` round-trip and XM multisample export),
IT files built in memory: headers, orders with `+++`/`---` markers, 8/16-bit
signed/unsigned/stereo/looped samples, packed patterns with IT mask/last-value
reuse, effect and volume-column conversion, channel panning, instrument
keyboard maps and envelope reduction, rendering and XM save/re-parse; IT2.14/
IT2.15 decompression against hand-derived bit-level vectors and a test-only
reference compressor round-tripping random, smooth and extreme 8/16-bit data
across block boundaries with all three bit-width change methods; truncation at
every byte length and random corruption never panic), XM round-trips (16-bit, 8-bit,
ping-pong loops, envelopes, sample maps), MOD round-trips/conversions, pattern
machinery (loops, delays, breaks, jumps, out-of-range `Bxx`), envelope
sustain/loop, panning/volume effects, ping-pong playback, pattern
editing/global undo/redo labeled actions/Pattern click audition with FX-envelope processing and stopped/paused gating/Pattern chord-type drop-up menu/WAV MP3 FLAC decode and drag-drop/import-browser decoding with `.loomtrak` embedding, import-browser multi-select/range/Ctrl+A/Space toggling, GROUP IMPORTED sidebar grouping and notice, multi-file drop grouped/separately/cancel prompt, multi-sample batch import, mouse block selection/edge auto-scroll/channel-header track selection/row-number whole-line selection/block selection frame with Loop? checkbox and F5 loop-preview/channel filtering/all-channel row preview/block selection preview/block copy/paste/transpose/interpolation, sample-map click/paint/MAP ALL, instrument/sample new-duplicate-move workflow, external audio drag/drop import into new instruments with self-contained `.loomtrak` round-trip, `text/uri-list` parsing, GRID non-destructive multi-instrument setup from instrument groups and five procedural drum kits (kick left / cymbal right, separate channels), target start-channel attach with data/group/arranger preservation, vertical row/column step/page editing, sound palette popup/hover preview/multi-instrument painting/drag-stroke undo, note/scale picker with scale snapping/OFF/scale persistence and scale dropdowns, FX badges/FX Assist GRID context/Apply Next/FX transforms, non-destructive FX preview override/AUTO/TEST/Space, click-select vs double-click clear, column extend/detach without channel deletion and column-edit state reset, column instrument picker remapping, active-grid preview and `.loomtrak` GRID/GRDS persistence, sidebar instrument +/- add/remove, single-pattern WAV export, MIDI rescan request, transparent lookahead limiter response/ceiling, audio monitor peak/counters/DSP load/limiter settings, alternating channel-lane shading, beat/bar background bands and eight-channel demo coverage, soft full-width pattern play-row tint, centered continuous follow rotation with neighbouring pattern context/row progress, pause/stop row-line snap and static row-number highlight, playback follow, dual
engine toggle, channel pager, transport, dialogs, save/open/overwrite, WAV and
MOD import/export, sample operations, envelope/sample-map mouse editing, Live
Jam clip launch/queue/paging/scale lock and scale dropdown, sidebar instrument list/mixer interactions, master/per-channel mixer volume scaling and fader drag/reset controls, Launchkey Shift+knob mixer mapping, export mixer snapshot, per-song mixer/limiter `.loomtrak` `MIXS` persistence and reset on song switch, contextual help topics/maps/text-fit checks and F1/dialog `?`/topic navigation/underlying-state preservation, clicked-tab F1 targeting, clickable map/legend detail pages, keyboard drill-down/back and dialog TAB HELP origin switching,
FX Assist catalog/parameter mapping/BCD rows/slider dragging/keyboard flow and
apply/undo including GRID context, Apply Next, and non-destructive draft preview, Guided Tutorial navigation/targets/lesson memory, Song Info metadata and author/tracker editing, S3M import-notes dialog (NOTES button, scrolling, wheel, close, help), colour theme preset parsing/aliases/cycling/mapping, top-bar THEME dropdown and `Ctrl+Shift+T` shortcut, deterministic distinct rendering for all nine presets with Classic VGA unchanged, channel group create/select/collapse/expand/rename/un-group/undo, collapsed-channel edit blocking, lane scrolling and `.loomtrak` v2 persistence with XM group stripping, pause/resume freezing and resume state, golden-pixel hashes for stable screens/dialogs and deterministic offline-audio RMS/peak smoke check, interactive scrollbars (click/drag/wheel across files, orders, pattern rows and lane picker), Song Arranger lane resolution, per-channel engine playback,
slot insert/copy/remove/canonicalization, `.loomtrak` project round-trips,
flattening/dedupe/pattern-limit errors, lane picker/To Pat UI flow and project
shortcuts, background WAV export progress/cancellation and streaming header
updates, pattern channel scrollbar arrows/track/thumb drag/Shift+Tab/horizontal
wheel, aspect-fit mouse coordinate mapping for resized/letterboxed windows, and
rendering of every screen and dialog, plus embedded application-icon grid/buffer decoding and X11 `_NET_WM_ICON` layout.

Cross-checks performed during development:

- `ffmpeg` (libopenmpt) decodes `assets/demo.xm` produced by the writer and the
  exported `.mod`; our render of the demo is 43.91 s vs. 43.98 s from
  libopenmpt, with 0.97 RMS-envelope correlation.
- Real ProTracker MODs from the libxmp test suite (including *flowerpower*,
  *ponylips*, *blue damage*, *Ode to Protracker*, *InstrSwapRetrigger*,
  *PatLoop-Break* and OpenMPT's Porta/Amiga-limit tests) were compared against
  libopenmpt renders. Song lengths match closely (e.g. *flowerpower* 108.32 s
  vs. 108.42 s, *ponylips* 124.81 s vs. 124.90 s, *blue damage* 44.81 s vs.
  44.90 s) and long-song RMS envelopes correlate at up to 1.00. This testing
  caught and fixed two real loader bugs: double BCD conversion of `Dxx` and
  sample data being read from unreferenced pattern slots. Test fixtures are not
  redistributed.
- The live GUI was exercised under X11 with synthetic mouse/keyboard events:
  playback with real audio, playback follow, pattern note entry, undo, block
  editing, envelope point editing, waveform selection and loop creation, and
  Live Jam launching/queueing across a pattern boundary. The resizable
  FullHD UI was verified live under Xvfb at 1920×1080, 1280×900 and 1600×800,
  including aspect-fit letterboxing and click mapping after resize.

## Scope and known differences from the original trackers

LoomTrak is a from-scratch tracker that fuses FastTracker II-style XM authoring
and playback with ProTracker-style MOD handling; it is not a cycle-exact
reconstruction of either 1990s binary:

- The audio path is floating-point with 4-point cubic interpolation and a
  transparent lookahead limiter, so it is not sample-for-sample identical to
  FT2's integer mixer.
  Effect timing and behavior follow FT2's tick model; tiny differences in
  vibrato/auto-vibrato rounding or interpolation remain possible.
- The UI is an original 960×540 logical pixel-art layout (16:9, opened at
  1920×1080 and freely resizable), not a pixel-identical copy of either
  DOS/Amiga tracker UI. Eight channels × 34 rows are shown at once (plus a spanning group banner, clickable toolbar) with
  horizontal row scrolling and a draggable channel scrollbar under the rows;
  the pattern and Jam grids extend down to the status bar, and the deck/sidebar
  mixer pages through 10-channel banks.
- File support covers XM load/save, 31-sample ProTracker-style MOD load/export,
  S3M and IT loading (converted to XM, see [S3M and IT import](#s3m-and-it-import)),
  PSID loading via the built-in 6502 player (see [SID (PSID) import](#sid-psid-import)),
  native `.loomtrak` projects, WAV/MP3/FLAC audio import, and WAV export. It
  does not implement XI
  instrument files, ADPCM/OXM compressed XM samples, 15-sample Soundtracker MODs,
  Startrekker `FLT8` split-pattern MODs, or every legacy tracker format.
  Stereo-flag XM samples import as stereo; XM and MOD exports downmix stereo
  samples to mono. MOD export is intentionally lossy as detailed
  above. XM and MOD cannot represent per-channel lane references or slot
  mutes, so those are preserved only in `.loomtrak` projects and flattened on
  XM/MOD export; lane source patterns differing in length are clipped/padded to
  the slot primary pattern length, and flattening over 256 patterns is an
  error rather than silent truncation.
- Samples per instrument are limited to 16, instruments to 128, channels to 32,
  patterns/orders to 256 each. Very large patterns (e.g. 1024 rows × many
  channels) may exceed the XM packed-size field when saving; the app reports
  the error instead of truncating.
- Live Jam uses existing orders/patterns as clips; it does not record audio
  clips. Scale lock previews notes only; it does not auto-write notes while
  playing. FX Assist is a friendly editor for standard XM effect bytes (it
  does not add new playback effects); volume-column shortcuts remain manual.
  Free-form automation lanes and drag-and-drop loading remain future roadmap
  items.

