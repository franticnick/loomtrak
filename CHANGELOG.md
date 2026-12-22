# Changelog

Release notes published on GitHub are built from the matching `## vX.Y.Z`
section below, combined with `.github/release-notes-template.md` (Downloads,
Highlights and license footer).

## Unreleased

- **Song title dialog actions:** clicking the top-bar song title now opens the
  **SONG / SONGS IN FOLDER** dialog for saved and unsaved modules alike (an
  unsaved module shows a save hint instead of falling back to Song Info) and
  adds **OPEN...** (`O`, browse any module/project), **NEW SONG** (`N`, confirms
  unsaved edits), **SAVE** (`S`, quick-save), **SAVE AS XM** (`A`),
  **SAVE PROJECT** (`P`), **EXPORT WAV** (`W`), **EXPORT MOD** (`M`) and
  **PAT WAV** (`T`) buttons beside the folder song list, INFO and CLOSE. For
  unsaved modules the folder list still shows supported songs in the last folder
  (and OPEN... is always available). Updated contextual help, CLI help,
  README/docs and UI tests (suite stays 204: 112 library + 92 UI).
- **Review fixes:** sidebar instrument-group header shortcuts (`Enter`/`Space`/
  `R`/`Del`) are now scoped to the Instrument screen so a selected header cannot
  hijack Pattern/Sample editing keys; F4/deck sample arrows keep auditioning
  the newly selected sample and deleting a sample stops its preview voice;
  starting song/pattern/GRID/selection playback clears stale sample-preview
  state; drum-kit free-slot selection respects configured (envelope/map-only)
  instruments and duplicate kits get unique GRID/channel-group names; Starter
  Kit drops/trims overlapping sidebar groups; channel-count changes clamp
  channel groups; GRID creation clears stale group-header selections. Added
  regression tests (suite now 204 total: 112 library + 92 UI).
- **GRID step sequencer (`Shift+F5` / `Ctrl+Shift+B`)**: generic tracker-style 16-step grid
  over ordinary pattern channels — instruments are columns left-to-right and
  time runs top-to-bottom. Create it from any sidebar instrument group (one
  column = one freshly appended channel, with a matching channel group named
  after the group) or from five built-in procedural drum kits (`BOOM`, `PUNCH`,
  `LO-FI`, `ELECTRO`, `CRUNCH`), whose synthesis and kits are adapted from
  **ShAIWhisperer's LoomTrak fork (MIT)** with credit. Kits place **Kick on the
  leftmost column** and **Cymbal on the rightmost column**, and every voice gets
  its own channel (no shared tom/hat lane or choke restriction). Column headers
  read `CHxx-II` (channel + instrument slot); column headers/`PICK`/`I` open a
  128-slot instrument picker that remaps existing hits on that column's channel
  independently of sidebar groups; `+ COL`/`Insert` appends and `- LAST`/`Del`
  removes only the last (rightmost) column/channel (minimum one column, channel
  block must stay at the tail) to avoid shifting pattern channels. Toggling
  steps writes ordinary `C-4` notes + instruments into the current pattern;
  16-step pages cover 16-row bars; ten columns fit at once and wider grids
  scroll horizontally (horizontal gesture, Shift+wheel, or selection follow).
  `NEW PAT` starts a fresh pattern/order; edits are undoable; `.loomtrak`
  persists the device in a trailing `GRID` chunk (XM/MOD keep the resulting
  notes/channels and drop the binding). Added 7 drum-synthesis, 4 GRID-domain,
  1 project and 2 UI tests plus GRID contextual help/docs (suite now 198 total:
  110 library + 88 UI). Updated GRID preview: pressing PLAY/F5 while
  on GRID loops only the current 16-step page with only GRID channels audible —
  other channels and song/order playback stay silent; STOP/F8 clears the
  preview filter and normal playback on other screens is unchanged. Added a UI
  test (suite now 199 total: 110 library + 89 UI).
- **F4 sample preview button and edit auditioning:** the Sample editor header
  now shows a **PLAY [Space] / STOP [Space]** button (same as `Space` or piano
  keys) for the selected sample with the live waveform playhead. Applying a
  destructive sample operation while a preview is active restarts the preview
  from the start so the edited result is heard immediately. Updated hints,
  contextual help and docs; covered in the existing sample-preview UI test
  (suite stays 202: 111 library + 91 UI).
- **GRID full-pattern preview on the GRID screen:** `F5`/top-bar `PLAY` keeps
  the grid-only current-page loop, while `F6`/top-bar `PTN` and a new **PLAY
  PAT** button in the GRID controls play the full current pattern with all
  channels (GRID notes together with the rest of the pattern); `F7` restores
  normal play-from-cursor on GRID. Updated hints, contextual/CLI help and docs
  plus the existing GRID preview UI test (suite stays 202: 111 library + 91
  UI).
- **Pattern selection playback:** drag-select a block in the Pattern editor
  (or use `Shift+Arrows`) and click the new **PLAY SEL** toolbar button or
  right-click inside the pattern grid to loop-preview only the selected rows
  and channels. Channels outside the selection are filtered from the audio
  (mute still applies), `F8`/STOP ends the preview, and normal playback from
  other screens/actions clears the filter. Added assertions to the existing
  preview UI test (suite remains 202: 111 library + 91 UI).
- **GRID tab shortcut:** the GRID tab now shows **`S-F5 GRID`** and opens with
  **`Shift+F5`** (the existing `Ctrl+Shift+B` still works). Top-bar tabs use
  compact padding so all function-key labels fit beside the live screen info;
  updated CLI/contextual help, docs and golden hashes.
- **GRID target start channel and overwrite:** the GRID setup screen now has a
  **GRID CHANNELS** selector (`<` / `>` buttons or `Left`/`Right`; **AUTO** or
  `Home` resets) to choose which channels the group/kit occupies before
  creating it. `AUTO` keeps the old append-after-last-channel behavior; choosing
  existing channels overwrites them — pattern cells for the target range are
  cleared across all patterns, arranger lane overrides reset to Primary, and
  overlapping channel groups are trimmed or replaced by the GRID channel group.
  Starts past the module are grown with empty channels; ranges past CH32 are
  rejected; creation remains one undoable snapshot. Added a GRID-domain test
  and a UI test.
- **INSTRUMENTS sidebar add/remove buttons:** the sidebar INSTRUMENTS panel
  header now has **+** and **-** buttons. **+** opens an **Add Instrument**
  chooser: new blank slot (first empty), import WAV as a new instrument (empty
  slot + WAV browser), Starter Kit, or any of the five default drum kits into
  free consecutive slots as instruments + a sidebar instrument group only (no
  channels/GRID are created). Dialog keys: `Enter`/`N`, `W`, `S`, `1`–`5`,
  `Esc`. **-** asks for confirmation and clears the selected instrument
  (samples, sample map, envelopes), leaving pattern notes untouched; removal is
  undoable and selecting a group header prompts to pick an instrument. Extended
  the UI test (suite now 202 total: 111 library + 91 UI).
- **Select-to-preview audio**: in the Instrument (`F3`) window, clicking a
  sample cell selects it and starts/restarts its C-4 audition; in the sidebar
  **INSTRUMENTS** list, clicking an instrument row selects it and previews its
  C-4 mapped sample (or first non-empty sample). Clicking another item switches
  the preview; Shift-click range selection stays silent and Space/PLAY remains
  toggle. Updated docs/help and UI tests.
- Sidebar **instrument groups** (`.loomtrak`): named, collapsible groups of
  contiguous instrument slots in the INSTRUMENTS list. Shift-click rows to
  select a range and press `Ctrl+G` on the Instrument screen (or with a sidebar
  range selected on any screen) to create a group; click a header to select it,
  click its arrow or use `Ctrl+Shift+G` / `Enter` / `Space` to toggle, `R` to
  rename and `Del`/`Backspace` to ungroup. Collapsed members are hidden and
  skipped by `Ctrl+Up/Down` and sidebar wheel navigation; headers/members use
  cycling accent colours and a left stripe, and the panel title switches to
  `INSTRUMENTS LN …` lane numbering while grouped. Stored as a trailing `IGRP`
  chunk in `.loomtrak` projects (ignored by XM/MOD export); create/remove/rename
  are undoable and collapse is view state. Instrument groups remain independent
  of channel groups. The built-in **Neon Circuit** demo now ships with three
  expanded groups — `DRUMS` (01–04), `SYNTH` (05–07) and `ACCENTS` (08–09) — so
  grouping is visible immediately on launch. Updated docs and Instrument F1
  help; added project/UI tests.
- Deck **ORDER** panel quick controls: tiny footer buttons `+` (add order),
  `-` (remove selected order), `N` (create a new pattern and insert an order
  for it), and `P-`/`P+` (assign the previous/next pattern to the selected
  order), reusing the existing F12 actions and status/undo behavior. Pattern
  screen help and docs updated; added a UI test.
- Generic, non-destructive **Pattern-editor channel groups** (feature branch):
  - `Ctrl+G` groups the selected contiguous channel range (or cursor channel);
    group header lanes show `v`/`>` arrows. Click a header to select it, click
    its arrow or press `Ctrl+Shift+G` (or `Enter`/`Space` while selected) to
    collapse/expand; `R` renames and `Del`/`Backspace` ungroups; `Esc` clears
    the selection.
  - Collapsed groups hide their member channels, which are neither drawn nor
    editable; cursor/navigation skips them and the horizontal bar scrolls lanes
    (`LN` label). No group mixer controls in this first version.
  - Expanded groups are visually marked: per-group accent colours tint member
    headers (with a left stripe), lanes and bracket rails; the group lane has a
    segmented LED activity meter driven by the aggregate level of its unmuted
    member channels while playing, with subtle header/lane brightening. Stopped
    tracks show only a dim tinted meter track.
  - Expanding/collapsing a group in Pattern view keeps its header and first
    revealed member lane in the viewport (shifting minimally at the right edge)
    and keeps the cursor on a visible channel, instead of leaving expanded lanes
    off-screen and snapping the view back.
  - Groups are stored in `.loomtrak` projects as a trailing `GRPS` chunk
    (names, ranges, collapsed state); XM/MOD export ignores them. Existing
    project files remain compatible and default `Classic VGA` rendering without
    groups is pixel-identical.
  - Added model/project/UI tests and docs.

## v0.8.0 — 2026-12-21

- Added **8 built-in colour theme presets** with neutral descriptive names,
  defaulting to the unchanged Classic VGA look: Classic VGA, Green Phosphor,
  Amber Phosphor, Cobalt, Royal Blue, Graphite Orange, Steel Teal and Lagoon.
- Cycle themes with **`Ctrl+Shift+T`** or the top-bar **THEME** button just
  before **`? F1`**; the status bar reports the new preset. Interactive changes are
  persisted automatically to a small per-user config file and restored on the
  next launch; `--theme NAME` selects a preset for the current launch (GUI or
  `--screenshot`), with aliases such as `green`, `amber`, `cobalt`, `royal`,
  `graphite`, `steel` and `lagoon`. Headless screenshots ignore the
  saved preference unless `--theme` is supplied.
- Themes are applied as a fast palette remap over the rendered frame; default
  Classic VGA remains pixel-identical so existing screenshots and golden hashes
  do not change. Functional accents (EDIT amber/yellow, REC red, limiter/VU
  colours) remain distinguishable in every preset.
- Theme presets are original palette interpretations; no logos, fonts, artwork
  or UI layouts are copied, and LoomTrak remains independent of any classic
  hardware or tracker rights holders.
- Added theme parsing/cycle/mapping/render tests, refreshed the MANUAL
  screenshot and updated README/User Guide/Reference/CLI docs.

## v0.7.0 — 2026-12-21

Polish and maintainability release; no playback or file-format compatibility changes.

- S3M/IT conversion notes are now visible in the GUI: Song Info shows a
  **NOTES (n)** button (when the import recorded lossy changes) that opens a
  scrollable **IMPORT NOTES** dialog with keyboard, wheel and `?` help
  support, and the CLI accepts `--dialog notes`. `loomtrak info` is unchanged.
- Discoverability: browsing that pauses follow now reports `Follow paused -
  dbl-click order jumps, Ctrl+F resumes`; the F1/MANUAL help screen and
  Pattern/Orders contextual help point out the title folder picker and
  double-click order play/jump.
- README gains a **Community builds** section linking ShAIWhisperer's fork and
  WebAssembly browser player (CRT mode, Master FX and chip synth remain
  fork-only).
- Internal code-shape cleanup: `src/ui/app.rs` and `src/ui/render.rs` were
  split into focused submodules (actions, editing, files, samples, playback,
  arranger, undo, pattern/instrument/sample/orders/dialogs/etc. renderers)
  with no behavior change.
- Release notes are generated from checked-in `CHANGELOG.md` plus
  `.github/release-notes-template.md` instead of a shell heredoc, so backticks
  and Markdown cannot trigger CI expansion failures and a missing section fails
  the release job.
- Added light regression smoke tests: deterministic golden pixel hashes for
  stable screens/dialogs, and a deterministic offline-audio RMS/peak check.
- Refreshed all documentation screenshots for the current UI, added Songs in
  Folder and Import Notes screenshots, and updated Song Info/folder/S3M-IT docs.

## v0.6.6 — 2026-12-21

- Double-click an order in the deck ORDER list or the F12 Orders screen while
  playback is running to switch to it immediately: Song jumps to that order
  from row 0, Pattern loop switches to that order's pattern, and Jam launches
  the slot. Single click still selects and pauses follow; stopped or paused
  double-click only selects.
- The jump re-enables centered follow and clears pending live-record state.
- F1 Orders/Pattern help, MANUAL notes, README, User Guide, Reference and CLI
  help updated.

## v0.6.5 — 2026-12-21

- Folder song browsing: click the carved yellow song title to open the
  **Songs in Folder** picker (sorted supported modules/projects, `*` marks the
  loaded song; click a row or press Enter to load, `I` or INFO opens Song
  Info).
- Fixed `<` / `>` buttons just before **PLAY**, `Ctrl+PgUp` / `Ctrl+PgDn`, and
  the Song Info `< PREV` / `NEXT >` buttons step through supported songs in
  the same folder with wrap-around; Song Info shows the folder position and
  the status bar shows it after loading.
- Stepping or picking keeps music playing in the same Song/Pattern/Jam mode
  and asks before discarding unsaved changes.
- Carved inset title well with crisp yellow title and red unsaved marker; long
  titles scroll as a marquee instead of being cut; duplicate module name
  removed from the deck header.
- F1 Songs in Folder help topic, `--dialog songlist`, docs and CLI updates;
  playback-follow help notes (scrolling pauses follow, `Ctrl+F` resumes).
- Release workflow hardening: escaped heredoc backticks so release publishing
  cannot be broken by Markdown code spans in release notes.

## v0.6.4 — 2026-12-21

- S3M and IT import: open Scream Tracker 3 (`.s3m`) and Impulse Tracker
  (`.it`) modules by converting them into the XM engine on load — notes,
  instruments, samples (including IT 2.14/2.15 compressed), envelopes, channel
  panning and effects translated to XM; lossy conversions are listed as import
  notes (GUI status bar + `loomtrak info`).
- Quick save never overwrites imported `.mod`/`.s3m`/`.it` files; it offers
  `<name>.xm` in the same folder instead.
- Converters tolerate cut-off sample data and damaged compressed samples.
- Ported from ShAIWhisperer's community fork (MIT), with thanks.

## v0.6.3 — 2026-12-21

- Visualizer (VIS tab, `Ctrl+K`): zero-crossing per-channel oscilloscopes
  (click a scope to mute), 40-band LED FFT spectrum with peak hold, and a
  mid/side stereo vectorscope with correlation meter.
- Click the deck SCOPE box on any screen to flip it to a mini spectrum.
- Contextual help topic, `--screen vis`, screenshot and docs.
- Ported from ShAIWhisperer's community fork (MIT), with thanks.

## v0.6.2 — 2026-12-20

- Framed SAMPLE MAP cells (18×9 boxes at 20 px pitch, clearer selected/mapped
  states).
- Instrument envelope click/drag aligned with shared envelope ticks;
  right-click deletes the hovered envelope point (undoable).
- Playback follow and sidebar/mixer polish.

## v0.6.1 — 2026-12-20

- Full-row beat and bar background bands in the pattern editor (every 4/16
  rows).

## v0.6.0 — 2026-12-20

- Centered, continuous pixel-smooth pattern follow with dimmed neighbouring
  orders/patterns; soft playhead illumination and beat/bar row bands.
- Eight-channel demo song, wider workspace (8 visible channels, wider cells).
- Sidebar AUDIO strip + Audio Monitor & Limiter dialog (DSP load, peak,
  limiter counters, ceiling presets and limiter bypass).
- Alternating odd/even channel-lane backgrounds.

## v0.5.0 — 2026-12-19

- Clean transparent stereo-linked lookahead peak limiter replacing the
  waveshaping soft limiter.
- Smooth continuous playback follow, playhead illumination and pause/stop
  snap polish.
- Sample workflow: click/drag/MAP ALL sample map, instrument/sample workflow
  buttons, live sample preview redesign.
- Linux ARM64 / Raspberry Pi packages with `--scale 1` default on ARM64 Linux.

## v0.4.3 — 2026-12-19

- Global Undo/Redo history with action labels and UNDO/REDO buttons.
- Mouse-drag block selection and channel-header track selection.

## v0.4.2 — 2026-12-19

- Live sample preview redesign and audio underrun fixes.

## v0.4.1 — 2026-12-19

- Scrollable 128-slot INSTRUMENTS sidebar list replacing the duplicate Orders
  box.

## v0.4.0 — 2026-12-19

- Editing workflows (edit step, live REC, chords, Pattern Tools, copy scopes),
  Novation Launchkey Mini MK3 integration, Sound Lab offline sample designer,
  sidebar channel faders and master strip, contextual F1 visual help, guided
  tutorial and documentation website.

## v0.3.1 — 2026-12-18

- Automatic MIDI keyboard input with preview, step/live record and sustain
  pedal; low-latency audio buffer request with fallback.

## v0.3.0 — 2026-12-18

- Instrument envelopes and auto-vibrato applied to keyboard preview; piano-key
  preview in Instrument/Sample editors and documentation.

## v0.2.0 — 2026-12-18

- Initial public release: dual-engine XM + ProTracker MOD tracker, pattern,
  instrument and sample editors, XM/MOD/WAV export and CLI render/info/demo.
