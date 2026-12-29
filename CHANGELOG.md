# Changelog

Release notes published on GitHub are built from the matching `## vX.Y.Z`
section below, combined with `.github/release-notes-template.md` (Downloads,
Highlights and license footer).

## v1.1.4 (2026-12-29)

Bug-fix and GRID/LOOM3 workflow release: macOS startup mouse mapping,
interactive song-list scrollbar, paused-row resume target, a redesigned GRID
SETUP with LOOM3 presets, and keyboard auditioning for Loom3.

- **macOS startup click mapping (`src/ui/mod.rs`, `src/native/macos_window.m`,
  `build.rs`):** the window now opens at `Scale::X1` on macOS (a 960x540-point
  window, Retina-sharp) and mouse coordinates are mapped against the live
  AppKit content rect instead of minifb's cached window size (which stayed
  stale after AppKit clamped the initial window or after zoom/full-screen).
  First clicks land where the pointer is without needing a resize; window
  save/restore uses the same live size.
- **Song list scrollbar (`src/ui/layout.rs`, `src/ui/input/mouse/scroll.rs`,
  `src/ui/render/dialogs/info.rs`, `src/ui/app/types.rs`):** the SONG /
  SONGS IN FOLDER modal's vertical scrollbar is now interactive (click track,
  drag thumb, wheel) and shares its geometry with the renderer; the selected
  song stays inside the viewport.
- **Paused pattern row retarget (`src/engine/mod.rs`, `src/ui/app/editing.rs`,
  `src/ui/input/pattern_mouse.rs`):** while paused, clicking another row,
  moving the cursor with arrows/PgUp/PgDn/Home/End, or clicking a row number
  moves the paused transport to that row (prime tick zero) so Space/PAUSE
  resumes from there instead of the original pause row; copy/paste block
  flows preserve it.
- **GRID SETUP redesign & LOOM3 presets (`src/ui/render/grid.rs`,
  `src/grid/acid.rs`, `src/ui/app/grid_ops/acid.rs`,
  `src/ui/render/dialogs/grid_acid_preset.rs`):** a wide LOOM3 ACID panel
  shows all ten built-in preset cards (Classic, Deep Sub, Square, Scream,
  Hard Acid, Liquid, Sub Drive, Slow Sweep, Rubber Glide, Bright Pluck) as
  one-click cards that create a named Loom3 GRID; **ALL PRESETS [L]** opens
  the built-in + custom preset picker targeting a new GRID and **ACID
  SEQUENCER [A]** creates the default; compact DRUM KITS and SID KITS columns
  sit to the right. Header buttons/underlines are aligned. GRID installation
  is atomic with instrument insertion and grid names stay unique.
- **Loom3 keyboard audition & KEY JAM (`src/ui/input/screen_keys.rs`,
  `src/ui/app/grid_ops/acid.rs`, `src/ui/app/grid_ops/area.rs`):** piano keys
  in STEP/ACID write the selected step and audition it through the live
  Loom3 voice (scale/root snapped), root-latch changes and transpose/octave
  adjustments play short Loom3 previews, and **K** toggles preview-only
  **KEY JAM** so you can play melodies through the Loom3 patch without editing
  steps (yellow banner).
- **Docs, help, screenshots & tests:** refreshed GRID setup screenshot,
  README/USER_GUIDE/REFERENCE/index/context-help/tutorial wording (paused-row
  resume, GRID setup presets, keyboard audition/KEY JAM), and new regression
  tests for song-list scrolling, paused-row retargeting, preset-card GRIDs
  and piano/KEY JAM previews; full suite now **594 tests (366 library unit +
  228 UI integration)**.
- **Arch packaging:** `packaging/arch/PKGBUILD` now depends on `libgcc`
  instead of the removed `gcc-libs` transitional package (Arch's 2026-12-24
  GCC library split).

## v1.1.3 (2026-12-28)

Major AI/MCP, LOOM3/Sound Lab, sample-editing, GRID and instrument-workflow
release, plus module refactoring and documentation/screenshot refresh.

- **AI/MCP composition & sound design toolkit (84 tools; `src/agent_api.rs`,
  `src/agent_tools_*.rs`, `src/agent_schemas_*.rs`, `src/music_theory.rs`,
  `src/timbre.rs`):** added scale/chord/roman-numeral helpers (`get_scale`/
  `describe_scale`, `set_grid_scale`, `write_progression`), seeded one-undo
  generators (`generate_melody`, `generate_bassline`, `generate_arp`,
  `generate_chords`, `develop_motif`, `critique_melody`), degree/roman/chord
  input in `write_track`/`set_pattern_notes`, scale/inversion/retrograde/
  arpeggio/legato `transform_pattern` operations, mixed-layer sound design
  (`add_layer`, `edit_layer`, `set_layer_type`, `remove_layer`,
  `apply_motion_recipe`, isolated `analyze_timbre`/`analyze_instrument`),
  all 17 LOOM3 parameters through `set_loom3_params`/`set_instrument_params`/
  `get_instrument`, full-field `set_sid_patch`, SID kit and LOOM3 acid
  generators (`create_sid_kit`, `create_grid_from_sid_presets`,
  `create_loom3_acid`, `generate_acid_line`), hex instrument labels and
  `replace_instrument`/`set_grid_column_instrument`, plus a `composition_playbook`
  in `get_agent_guide`. All tool input schemas now emit valid single JSON Schema
  types with a regression test; live MCP calls run on a background worker so long
  renders/analysis no longer freeze the UI.
- **LOOM3 & Sound Lab (`src/acid.rs`, `src/synth/`, `src/ui/sound_lab.rs`,
  `src/ui/render/dialogs/sound_lab.rs`, `src/preset_store.rs`):** LOOM3's
  303-style voice gained 9 parameters (filter attack, amp decay/release, slide
  time, key tracking, accent decay, pulse width, sub oscillator and pre-filter
  drive) exposed as 15 rotary knobs, with four new presets (10 LOOM3 presets,
  74 total) and backward-compatible recipe v3/17-byte patch codec. Added
  **SAVE PRESET [P]** custom user presets persisted in the per-user `presets`
  file with green `*` entries in the scrollable browser, piano-key auditioning
  in Sound Lab (`Z`–`M` / `Q`–`U`, release-to-stop, `Shift+Up/Down` octave,
  `Shift+R` reseed), and a **LOOM3 preset list** for Add Instrument.
- **GRID & LOOM3 workflows (`src/grid/`, `src/ui/render/grid.rs`,
  `src/ui/app/grid_ops/`, `src/ui/render/dialogs/grid_*.rs`):** GRID SETUP
  redesigned with Record Audio → Slice → GRID and Slice Sample → GRID cards,
  target channels, existing GRID tabs, curated **CHIPTUNE / SID kits** plus a
  custom SID kit picker, five drum kits and LOOM3 ACID. Added the horizontal
  LOOM3 ACID sequencer (live knobs, NOTE/OCT/GATE/ACC/SLD/CUT-RES lanes,
  RAND/MUT/rotate/transpose, presets), clickable `< preset name (i/N) >`
  selector (arrows apply immediately, clicking the name opens the list, `I`
  opens the picker), clickable GRID title with a scrollable list of existing
  GRID instruments, and a **four-page STEP overview** for single-column Loom3
  GRIDs: `PAGE 1`–`PAGE 4` columns side by side with cross-page click/drag
  editing, page-local block selection, page-boundary arrow navigation, all-pages
  PLAY preview, and page-header single-page preview. Added the OFF key-off grid
  palette tile and stopped stale SID/LOOM3 hover previews.
- **Add Instrument chooser (`src/ui/render/dialogs/mod.rs`,
  `src/ui/app/grid_ops/acid.rs`):** added a direct **NEW LOOM3 INSTRUMENT -
  10 PRESETS + CUSTOM (A)** entry that opens the built-in + custom LOOM3 preset
  picker and creates a standalone one-layer Loom3 instrument in one undoable
  step (no channel/GRID changes); menu also keeps Sound Lab, blank, audio
  import, Starter Kit and five drum kits.
- **F3 Instrument & Sample editor (`src/ui/render/instrument/`,
  `src/ui/render/sample.rs`, `src/ui/render/dialogs/slice.rs`,
  `src/ui/app/slice.rs`, `src/ui/app/sample_view.rs`):** F3 redesigned as a
  layer hub (full-width instrument bar, ENVELOPE/MAP tabs, 16-slot vertical
  layer rack/toolbar, adaptive audio/patch inspector, LAYER PREVIEW strip with
  scrubbable playhead). Sample Editor gained a zoomable waveform workspace
  (time ruler, selection/loop lanes, zoom 1×–64×), tabbed EDIT / LOOP-FX /
  PARAMS / INFO inspector, a full **Slice Sample** planner (Transient /
  Beat Grid / Equal / Manual, float sensitivity knob, slice audition with live
  playhead, immediate selected-slice removal, MERGED INSTRUMENT / INSTRUMENT
  GROUP + GRID / SPLIT INTO LAYERS destinations), New Layer → RECORD and quick
  Slice After on recordings; the Record dialog remembers the input device and
  gained remembered device selection, live L/R + time cards, target toggles
  and Slice After integration.
- **Sidebar & Arranger polish:** sidebar instrument rows now double-click
  straight to the sound editor (Sound Lab / Sample / New Layer / F3) and
  right-click rename; multi-select/remove/ungroup behavior, drag reorder and
  project persistence preserved. Arranger channel headers got taller retro
  **ROUTE** / **PAN** buttons with 8×8 pixel icons and clearer active states
  plus the ROUTE-focused Routing modal and anchored pan popup.
- **Stability and platform fixes:** X11 stuck Shift/Ctrl modifier detection
  via physical keymap query; paused pattern click-audition snapshots/restores
  transport; recorder hang fixes and remembered input device; fixed LOOM3/SID
  preview tracking, GRID palette preview stop and New Layer dialog width.
- **Refactoring, tests and docs:** split monolithic agent/UI/model/grid/
  mix-analysis/render/context-help modules into focused submodules with
  re-exports; full suite now **588 tests (364 library unit + 224 UI
  integration)**, with updated README, User Guide, Reference, AI & MCP, Help,
  Building/CLI, MIDI/Launchkey and docs home pages, release-notes template,
  contextual F1 help topics and refreshed screenshots (including Sound Lab,
  GRID setup/editor/LOOM3 ACID, Add Instrument and new STEP overview).

## v1.1.2 (2026-12-27)

Pattern-management, AI Assist editbox, GRID editing and instrument-list fixes.

- **Pattern picker deletion (`src/model.rs`, `src/ui/app/editing.rs`, `src/ui/render/pattern.rs`):**
  deleting patterns from the PAT dropdown now works even when they are referenced:
  order slots whose primary pattern is deleted are removed with it (keeping one
  order when all slots go), Arranger lane overrides borrowing a deleted pattern
  reset to `Primary`, orders/lanes/selection are reindexed, and the picker
  shows `LANE` usage for lane-only patterns. At least one pattern must remain;
  deletion is undoable as one step.
- **New patterns open in the Pattern editor (`src/ui/app/arranger.rs`, `editing.rs`, `actions.rs`):**
  `New Pat` / deck `N` create the pattern, select its new order and switch to
  the Pattern screen outside GRID (GRID `NEW PAT` still switches GRID to it);
  an unreferenced detached pattern no longer stays active after creating a new
  one, and order-limit pattern creation opens detached via `pattern_edit`.
- **AI Assist editboxes (`src/ui/app/ai_assist_ops.rs`, `src/ui/render/dialogs/ai_assist.rs`,
  `src/ui/input/`):** the chat log has mouse-wheel scrolling (with bottom
  auto-follow, detaching when scrolled up) and a clickable/draggable vertical
  scrollbar; clicking in the prompt or Settings text fields places the caret at
  that character with anchored horizontal scrolling; holding
  `Backspace`/`Delete`/`Left`/`Right` auto-repeats (400 ms delay, 45 ms rate)
  in all AI dialog fields; file-write confirmation suppresses repeats.
- **GRID usability and velocity editing (`src/grid.rs`, `src/ui/render/grid.rs`,
  `src/ui/app/grid_ops/*`, `src/ui/input/*`):** `Delete`/`Backspace` clears the
  cursor GRID step or selected block (columns stay on `- LAST` / `Ctrl+Delete`);
  the info strip shows `STEP C-4 VEL 6/8`; the `- V8 +` stepper is
  context-aware (changes a lit cursor step/selected block's velocity, or sets
  paint velocity 1–8 for new steps on an empty step); `Ctrl+Wheel` nudges step
  velocity; new notes from click/drag/Enter/piano use paint velocity; footer
  banners flag clipboard paste mode, ROOT latch and ACID view.
- **Instrument list (`src/ui/input/global_keys.rs`, `src/ui/app/samples.rs`):**
  deleting a selected instrument-group header with `Del` (with list focus) or
  the sidebar `-` button now ungroups it on any screen (undoable; member
  instruments keep their slots) instead of being refused or falling through to
  the active screen's Delete.
- **Tests and docs:** 523 tests (325 library unit + 198 UI integration),
  updated USER_GUIDE/REFERENCE/AI_AND_MCP documentation.

## v1.1.1 (2026-12-27)

Major routing, analysis, audio and AI/MCP composition release, plus a full
project/license audit and documentation refresh.

- **Arranger (`src/ui/render/arranger.rs`, `src/ui/render/top.rs`, `src/ui/app/arranger.rs`):**
  the `MATRIX` tab is now **`ARRANGER`** everywhere (tab bar, Orders, help,
  tutorial, strings and docs); the redundant in-screen `SONG ARRANGER` title
  is gone so the slot strip owns the top row. Channel headers are two-line
  panels with routing flags (`A`/`B`/`F`/`D`) plus **`ROUTE`** (opens the
  Routing modal focused on that channel) and **`PAN`** (anchored popup with
  slider, `L`/`C`/`R`, `-`/`+`; drag, wheel and Esc/arrow keys) buttons.
- **Routing & automation (`src/routing.rs`, `src/ui/render/dialogs/routing.rs`,
  `src/engine/mixer.rs`, `src/engine/mod.rs`, `.loomtrak` `MIXR`):**
  per-channel **Send A → Delay** / **Send B → Reverb** taps, low-pass filter
  and source-triggered sidechain ducking (depth/release); shared wet-only
  Delay and Reverb send buses; absolute song-row **Volume / Pan / Filter /
  PWM** automation lanes; eight macros; MIDI learn for all 12 Master FX knobs
  and macros. The **CHANNELS** tab replaces `- value +` rows with a 2×3
  rotary-knob rack reusing the GRID/Sound Lab dial style (vertical drag, mouse
  wheel, keyboard, clickable channel rows, scrolling beyond 12 channels).
  Every edit is live, undoable and persists in `.loomtrak`.
- **Per-song mixer/limiter state (`src/mix_state.rs`, `src/project.rs` `MIXS`):**
  `Module.mixer` stores master volume, channel volume/pan/width, mute/solo,
  limiter enabled/ceiling; the engine syncs it on every mixer change, songs
  load their own mix when opened/switched (neutral defaults for non-project
  formats), the `MIXS` chunk is omitted when neutral, and `set_mixer` updates
  the stored state in headless and live MCP sessions.
- **Mix Analysis (`src/mix_analysis.rs`, `src/ui/render/dialogs/analysis.rs`,
  `src/ui/app/analysis_ops.rs`):** offline deterministic analysis through
  the live mixer/limiter with a six-tab report (**ANALYZE** / `Ctrl+Shift+A`):
  loudness (K-weighted LUFS, true peak, RMS, crest), 10-band and 30-band
  third-octave spectrum, per-channel masking conflicts, heard vs limiter-bypass
  clipping/limiter events, master-vs-stems linearity/contribution and
  per-order arrangement energy/coverage — each with actionable feedback.
  Exposed to MCP as `analyze_mix`, `analyze_spectrum`, `analyze_masking`,
  `analyze_clipping`, `compare_stems` and `analyze_arrangement`.
- **MIDI export (`src/midi_export.rs`):** Standard MIDI File type 1 (96 PPQ)
  export from Orders or Song title (**MIDI**; Song, current Pattern or
  Selection/Current-channel scopes) with channel tracks, order markers, `EDx`
  delays, CC7/CC10, program changes and MCP `export_midi`; updated dialog
  screenshot and docs.
- **Stereo/long samples, sample editor and recording (`src/model.rs`,
  `src/project.rs` `STRS`, `src/sample_edit.rs`, `src/resample.rs`,
  `src/recorder.rs`, `src/ui/app/record_render.rs`,
  `src/ui/render/dialogs/record_render.rs`):** true interleaved stereo
  samples with lossless `.loomtrak` `STRS` PCM and no internal frame cap
  (XM/MOD exports keep the legacy mono/131,070-frame limits and warn); stereo
  waveform lanes, mid/side tools, RMS/correlation stats, **Trim** and
  **Slice** (transient slicing into a pitch-compensated new instrument);
  CPAL **Record** dialog (device picker, live meters, mono/stereo take,
  New/Current instrument) and offline **Render** to sample (pattern, soloed
  channel or full song, optional normalize).
- **AI/MCP composition primitives (65 tools; `src/agent_tools_compose.rs`,
  `src/agent_tools_music.rs`, `src/agent_api.rs`, `src/agent_tools_pro.rs`):**
  atomic validated **`write_track`** (bar/beat/step addressing, chords,
  lengths/auto-OFF, scale snap, dry-run, structured applied/rejected/warnings)
  and the same engine behind `set_pattern_notes`; symbolic
  **`analyze_composition`** / **`critique_song`** scorecard with located
  issues; **`create_starter`** templates for techno/house/acid/synthwave/
  chiptune/DnB/hip-hop/electro (drum GRID, bass, chords, lead, mix/sends,
  2 patterns, orders); role/tags/looped/needs_off metadata and filters on
  **`list_presets`**; drum-kit **`create_grid_kit`** voice mapping,
  **`get_grid`** inspector and **`generate_drums`** style grooves/overrides/
  swing/fill; updated `get_agent_guide`, schemas, docs and smoke coverage.
- **Other MCP additions:** routing/automation (`get_routing`, `set_routing`,
  `set_automation`), mix analysis tools, `export_midi`, stereo/sample tools
  (`slice_sample`, `render_to_sample`, stereo `edit_sample` ops),
  `batch_transform`, groove/humanize, arrangement editing and per-song mixer
  tools; read-only tools stay undo-free.
- **Docs, help and packaging:** refreshed README, User Guide, Reference, AI &
  MCP, MIDI & Launchkey, Help & Tutorial, docs home hero/links and release
  notes template for the current UI; updated F1 context help, tutorial, manual
  and `--help`; added routing/MIDI-export/Mix-Analysis screenshots; regenerated
  documentation screenshots; updated default Arch/Windows packaging versions.
- **License and dependency audit:** regenerated `THIRD_PARTY.md` and
  `THIRD_PARTY_LICENSES.md` for the current lockfile — **169** third-party
  packages, **46** compiled by the Linux build, all permissive (MIT,
  Apache-2.0, BSD, ISC, Unlicense, Zlib, Unicode-3.0 or permissive options);
  only target-only `r-efi` lists an LGPL alternative, unused. Added pinned
  upstream license copies for `objc2`/`objc2-*`, `block2`, `dispatch2`,
  `dlopen2`, `jni`/`jni-macros`, `ndk`/`ndk-sys`, replaced stale `ndk` copies
  and kept `sdl2-sys`'s bundled SDL notice; the generator now fails on
  undeclared or copyleft-only dependencies. Project remains MIT (`LICENSE`,
  `Cargo.toml`, terms and docs consistent).
- **Project format cleanup:** removed the legacy `.loomtrak` v1 reader and its
  compat tests/docs; `.loomtrak` is v2-only now (v1 files return a clear
  unsupported-version error).
- **Security & data-integrity fixes:** the updater refuses non-HTTPS URLs and
  fails closed unless the downloaded asset matches `SHA256SUMS.txt`; atomic
  saves and streaming WAV exports create unique temp files with `O_EXCL` and
  never replace a good file after a failed write; long-sample loop points are
  preserved via a new `STRL` chunk; per-GRID scales are no longer overwritten
  by the song-level `SCAL` chunk; IT import bounds old-format envelopes, caps
  malicious compressed-sample lengths before allocation, and applies the
  unsigned bias after delta integration.
- **MCP & UI fixes:** `set_song_meta` validates all fields (including scale
  names/roots) before mutating or pushing undo; `transform_pattern` /
  `batch_transform` reject wrong-typed `pattern`/`patterns`/`ch`/`channels`
  instead of targeting the whole song; `import_sample` respects the 16-layer
  cap and rejects legacy SID-only slots instead of wiping them; `edit_sample`
  shifts/clamps loops across trim, crop and reverse; routing macro row buttons
  edit the clicked row and the automation edit row follows playback; the GUI
  Render-to-Sample bounce uses the live limiter state; Mix Analysis wheel
  scrolling works and modal dialogs block background wheel selection.
- **Quality & docs fixes:** strict `cargo clippy --all-targets --locked -- -D
  warnings` is clean again (removed a redundant pan clamp/iterator allocation/
  single-match); autosave PID parsing rejects out-of-range PIDs before
  `kill(0)`; fixed stale test counts, `cpal`/`libc` versions, broken guide
  anchors and generated-license prose; refreshed screenshots and release
  notes template.
- **Tests:** **511 passing (321 library + 190 UI)** plus docs `mkdocs build
  --strict` and release build verification.

## v1.1.0 (2026-12-26)

Welcome dialog logo polish.

- **Welcome header logo (`src/ui/render/dialogs/welcome.rs`):** the `LOOM` and `TRAK` words now sit together as one `LOOMTRAK` title (the second word was offset by `4 * 24px` while the 3×-tall glyphs still advance 8px each, leaving a 64px gap), and the version pill moved in to follow the title directly.
- **Tests:** **410 passing (242 library + 168 UI)**.

## v1.0.9 (2026-12-26)

Fix: the Welcome dialog's bundled demo buttons now work in the release
packages and AppImages.

- **Embedded demo songs (`src/demo.rs`, `src/ui/app/welcome.rs`, `src/ui/app.rs`):** `midnight_acid.loomtrak`, `neon_circuit.loomtrak` and `firebreather.loomtrak` are compiled into the binary. The Welcome buttons still prefer a `demos/` file when running from a repo checkout, otherwise they load the matching embedded song — Firebreather and Neon Circuit no longer fail silently and leave the startup Midnight Acid song loaded in packages that do not ship the repo's `demos/` folder. The startup module reuses the shared embedded Midnight Acid bytes.
- **Tests:** **410 passing (242 library + 168 UI)**, including a Welcome test that loads every demo through the embedded fallback and clicks each rendered demo button, asserting the matching song title.

## v1.0.8 (2026-12-26)

Security hardening for AI credentials, scale-aware transpose in the Pattern
block frame and MCP, channel-group banners that no longer cost a lane column,
and AppImageHub compliance.

- **AI key & bridge-token hardening (`src/ai_assist.rs`, `src/project.rs`, `src/mcp_bridge.rs`):** the API key is passed to `curl` over stdin (`-K -`) instead of argv; remote endpoints require `https://` when a key is set; `ai_config` and `live-mcp.json` are created owner-only (`0600`) from the first byte via `write_file_atomic_private`; request bodies use private `O_EXCL` temp files; embedded newlines are rejected; `AiConfig` Debug redacts the key; `is_local_url` parses the authority instead of prefix-matching.
- **AppImageHub fixes:** the X11 window now sets `WM_CLASS` (`loomtrak` / `LoomTrak`) and both desktop files add `StartupWMClass=LoomTrak`; the AppImage asset is named `LoomTrak-<version>-x86_64.AppImage` (no `Linux` in the name).
- **Selection-frame transpose buttons:** Pattern block frames show **▼ / ▲** buttons beside `Loop?` — one scale step while `LOCK` is on (else ±1 semitone), **Shift+click** for a full octave (scale-snapped when locked), with undo, status wording and hover hints. `Ctrl+Shift+Up/Down` follows the same scale-lock rules.
- **MCP transpose parity:** `transform_pattern` transpose follows the song scale `LOCK` by default via the shared scale-step helper, `snap_to_scale` overrides, a new `channels` array expresses block ranges, hidden SID automation is cleared and out-of-range notes are skipped.
- **Pattern visuals:** soloed channel headers show a yellow **`SOLO`** badge like the red `MUTE` badge; grouped member lanes get a stronger accent tint (16%). Expanded channel groups **no longer occupy a lane column** — a spanning group banner above the member channels shows the name, fold arrow, GRID badge and a 5-segment aggregate meter (visible rows: 34; collapsed groups keep their header lane and vertical meter).
- **Transport:** `Shift+Space` restarts the current pattern from row 0 (or the armed selection loop / GRID page preview from its start).
- **Docs, help and hints:** README, USER_GUIDE, REFERENCE, index, HELP_AND_TUTORIAL, F1 context help, the MANUAL overlay, tutorial and `--help` updated; golden hashes refreshed for the updated Pattern and help screens.
- **Tests:** **409 passing (242 library + 167 UI)**.

## v1.0.7 (2026-12-26)

New **Firebreather** demo song (Prodigy-style big beat / acid) and a third
Welcome dialog demo shortcut.

- **New demo song `demos/firebreather.loomtrak`:** 140 BPM, E minor,
  16-channel big-beat / acid track: CRUNCH kit breakbeats, LOOM3 acid bass
  with `Zxx`/`Yxx` filter automation, saw rave riff, arpeggiated hoover stabs,
  siren/riser FX, breakdown pad, tuned CRUNCH BUS Master FX, and a 10-slot
  arrangement (Intro → Build → Drop A → Break → Drop A → Drop B → Acid Riot →
  Drop B → Final Drop C → Outro).
- **Welcome dialog:** added a full-width **Firebreather** button on a second
  DEMOS row (`WelcomeOpenDemo(2)`), per-demo "not found" status messages, and
  shifted the OPEN FILE row up to fit the extra row.
- **Docs:** Welcome demo list updated in `docs/AI_AND_MCP.md`.
- **Tests:** **398 passing (236 library + 162 UI)**.

## v1.0.6 (2026-12-26)

Expanded MCP studio control (**42 tools**), sound-design tools, custom sample
import, FX-code awareness, and draggable AI Assist dialog.

- **Sound design & sample import MCP tools (`src/agent_api.rs`):**
  - Added **`get_instrument`**, **`set_loom3_params`** (`waveform`, `tuning`,
    `cutoff`, `resonance`, `env_mod`, `decay`, `accent`, `drive` with auto
    re-render), **`set_instrument_params`** (mix/envelope + Sound Lab
    synth/drum/FX knobs with exact `CTL_*` bounds and auto re-render), and
    **`set_sid_patch`** (live ChipTune/SID patches).
  - Added **`import_sample`** (WAV/MP3/FLAC via `audiofile::load_audio_file`
    with pitch-preserving `rel_note`/`finetune`, optional looping and layer
    mode) and **`list_effects`** (full `fx_assist::defs()` catalog `0..Z`,
    `E1..EE`, `X1`/`X2`, `Y`/`Z` LOOM3).
  - Completed `set_master_fx` JSON schema and returned `instrument_slot` from
    `create_loom3_acid`.
  - Injected a compact dynamic FX-code cheat sheet into the built-in AI Assist
    system prompt (`src/ai_assist.rs`).
- **Full studio & live GUI MCP tools (`src/agent_tools_ext.rs`, `src/ui/app/ai_assist_ops.rs`):**
  - Added **`set_instrument_envelope`** (`vol_env`/`pan_env` breakpoints,
    sustain/loop flags, `vibrato`), **`clone_pattern`**, **`transform_pattern`**
    (`transpose` + scale snap, `scale_velocity`, `humanize`, `rotate`, `clear`,
    `euclidean`, `resize`), **`edit_sample`** (`dc_remove`, trim, reverse,
    fade-in/out, normalize, loop points, `sample_map`), **`set_groups`**,
    **`apply_master_fx_preset`**, **`export_stems`**, windowed
    `analyze_audio` (`start_order`), and `restart_pos` in `set_song_meta`.
  - Added live GUI **`set_mixer`** (`global_volume`, `master_volume`, `swing`,
    `restart_pos`, limiter, per-channel vol/mute/solo), **`transport`**
    (`play_song`, `play_pattern`, `stop`, `pause`, `jump_order`,
    `switch_screen`, mute/solo), and real live GUI **`undo` / `redo`** wiring.
- **Draggable AI Assist dialog:** drag anywhere on the title bar (leaving `?`
  clickable); clamped inside the viewport and remembers its position during the
  session.
- **Tests:** **397 passing (236 library + 161 UI)**.

## v1.0.5 (2026-12-26)

AI Assist, live MCP server, Welcome dialog, static CDN updater, dynamic JAM
pads, and dependency upgrades.

- **MCP Server (`loomtrak mcp [--live | --file PATH | --new]`):**
  - Added shared zero-dependency JSON parser/serializer (`src/json.rs`),
    26-tool music-semantic `agent_api` (`src/agent_api.rs`) with
    `set_matrix_slot` auto-extend (up to 256 slots), `set_matrix_orders`,
    `delete_matrix_slot`, and enriched spectral/stereo/per-channel
    `analyze_audio` (6-band Hann-windowed FFT, crest factor, correlation,
    stereo width, spectral centroid, per-channel peak/RMS).
  - Added stdio JSON-RPC 2.0 MCP server (`src/mcp.rs`) and loopback
    token-authenticated live GUI bridge (`src/mcp_bridge.rs`, `live-mcp.json`
    mode `0600`) with GUI undo integration.
- **In-app VGA AI Assist panel (`AI` button / `Ctrl+Shift+I`):**
  - Added `CHAT` & `SETTINGS` modal (`src/ai_assist.rs`, `src/ui/app/ai_assist_ops.rs`,
    `src/ui/render/dialogs/ai_assist.rs`) supporting OpenAI-compatible APIs,
    live SSE streaming with animated spinner, elapsed timer, round/phase/tool
    timing, live token count & `tok/s` strip, `0600` `ai_config` storage (never
    in `.loomtrak`), one-click **Ollama / llama.cpp / LM Studio** discovery,
    starter chips, and single-step undo per AI prompt (up to 6 tool rounds).
  - Fixed interactive typing in `CHAT` and `SETTINGS` via `App::handle_text_chars`
    and added clear `NOT CONFIGURED` / `OPEN SETTINGS` setup UX and friendly
    error guidance.
- **Startup Welcome dialog & Update Checker:**
  - Added Welcome dialog (2× pixel-art logo, version pill, inline crash
    recovery, recent projects, 2 demos, 4 templates, persisted toggles; click
    top-left `LoomTrak` logo to reopen).
  - Added zero-dependency GitHub updater (`src/updater.rs`) fetching static
    CDN-backed `latest.json` release assets (generated by `release.yml`), 24h
    cooldown cache (`settings`), pure-Rust SHA-256 verification, and
    `gdebi-gtk` / `xdg-open` launch for Linux `.deb` packages.
- **Dynamic `JAM` pads:** `SCALE PADS` / `FREE PADS` now match the exact note
  count of the selected scale (12 / 8 / 7 / 6 / 5 / custom).
- **Dependencies:** upgraded `cpal` `0.15.3` → `0.18.2` (`Apache-2.0`,
  pruning ~30 transitive crates including `bindgen`, `oboe`, and `windows 0.54`),
  `libc` `0.2.191` → `0.2.192`, and `cc` `1.15.0` → `1.16.0`. All 12 direct
  dependencies remain MIT and/or Apache-2.0.
- **Docs & screenshots:** added `docs/AI_AND_MCP.md`, updated `README.md`,
  `docs/USER_GUIDE.md`, `docs/REFERENCE.md`, `docs/BUILDING_AND_CLI.md`,
  `docs/index.md`, `mkdocs.yml`, and refreshed screenshots (including
  `welcome.png`, `ai-assist.png`, `ai-settings.png`, `jam.png`, and `themes.png`).
- **Tests:** **393 passing (233 library + 160 UI)**.

## v1.0.4 (2026-12-26)

Multi-instance autosave safety and repository cleanup release.

- **Per-instance autosave files:** each running LoomTrak process now writes
  `autosave-<pid>.loomtrak` in its state directory and removes only its own
  file on clean exit, so simultaneous instances never overwrite or delete each
  other's unsaved work or trigger false crash-recovery prompts.
- **Crash-recovery discovery & prompt:** startup scans the state directory for
  legacy `autosave.loomtrak` and orphaned `autosave-<pid>.loomtrak` files,
  ignores files owned by live PIDs, restores the newest stale backup, and names
  the recovered song (title + original filename) in the prompt. The `.path`
  sidecar is committed before the payload so a crash mid-save cannot pair new
  work with an old path.
- **Esc confirms No:** Esc/N/Backspace on confirmation dialogs now runs the
  dialog's No action, so dismissing crash recovery discards the orphaned
  autosave and its sidecar instead of only closing the dialog.
- **Test-suite cleanup:** removed external-tune-dependent SID fixture tests
  from the suite; remaining SID parser and register-automation coverage uses
  generated in-memory fixtures. Suite: **376 tests (215 library + 161 UI)**.

## v1.0.3 (2026-12-26)

Major workflow, UI polish, `F12 SONG`, `MATRIX`, `JAM` (Tiers 1–3), Master FX
DC blocker, and `Midnight Acid` mastering release.

- **`JAM` Live Clip & Stem Launcher overhaul (Tiers 1–3):**
  - **Color-coded clip tiles** using `pattern_color`, left accent bars, `*`
    override badge, active-channel dot strip, live bottom progress bar, and
    `NEXT IN Xr` quantize countdown.
  - **Launch Quantization (`Q:PAT` / `16r` / `32r` / `NOW`, `Shift+Q`)** and
    **`LOOP` / `SEQ` auto-chain (`Shift+C`)** in the audio engine with wait-free
    `jam_launch_seq` telemetry.
  - **Capture Performance (`CAP`, `Shift+R` / `APPLY`, `Shift+A` / `CLR`):**
    records live clip launches into a temporary sequence and commits them to
    song orders (undoable, preserving lane overrides).
  - **`STEMS` mode (`Tab`):** scene × channel live mute/launch matrix with VU
    bars, horizontal/vertical scrolling, and `ALL ON` unmute button.
  - **Clickable 2×4 `SCALE PADS`** strip in the right `JAM` panel (one octave in
    the locked root/scale).
  - **`Ctrl+1–0`** queues clips 01–10 on the current page (`Ctrl+Shift+1–0`
    launches immediately), leaving the full two-octave tracker piano keyboard
    untouched.
- **`MATRIX` (Song Arranger) full slot workflow:**
  - **Double-click `SLOT`** column to start playback from that slot (or jump
    immediately while playing), with `>` playing marker and auto-follow.
  - **Vertical scrollbar** for long songs (`ARR_SCROLL_*`), wheel scroll pausing
    follow, and `ensure_arranger_visible()` after every slot edit.
  - **Compact grouped header toolbar:** `+New` (empty pattern slot, `Ctrl+Shift+N`),
    `Dup` (`Insert`/`Ctrl+D`), `Del` (`Ctrl+Delete`), `Up`/`Dn` (`Ctrl+Up/Down`),
    `Copy` (`Ctrl+C`), `Cut` (`Ctrl+X`), `Paste` overwrite (`Ctrl+V`) /
    paste-insert (`Ctrl+Shift+V`), `Pick`, `To Pat`, `Save`, plus live `CLIP`
    readout in the Inspector.
  - **Right-click `SLOT` context menu** with all 10 actions (Play, New Empty,
    Duplicate, Copy, Cut, Paste, Paste Below, Move Up, Move Down, Delete).
  - Fixed `SLOT` header overlapping `CH01` (`ARR_GUTTER` 30 → 38).
- **`F12 SONG` (refocused from `F12 ORDERS`):**
  - Replaced the duplicated order list with **Pattern Usage (`PATTERNS XX (Y used)`)**
    counting **effective channel-lane usage** (respecting `*Pxx` and `OFF`
    overrides), with double-click to open any pattern straight in `F2 PATTERN`.
  - Added `Matrix`, `New Pat`, `Info`, `Exp MOD`, `Exp WAV`, and `Pat WAV` song
    action buttons; fixed tight `Restart ord` label spacing; updated Inspector
    (`SCREEN SONG`) and contextual `F1` help (`PATTERN USAGE`, `SONG ACTIONS`).
- **Master FX Rack polish & DSP:**
  - Added a zero-allocation **~15 Hz DC blocker** after the Drive/Crush stage in
    `src/master_fx.rs` to eliminate asymmetric saturation DC buildup before
    Delay, Reverb, and the limiter.
  - Added header **`?`** contextual help button, dedicated `HelpTarget::MasterFx`
    `F1` topic, global **`Ctrl+Shift+E`** shortcut, clickable `MFX ON/OFF` in the
    `MODULE` deck, in-modal shortcuts (`B`/`M`, `1`/`2`/`3`, `S`, `[`/`]`), and
    `--dialog masterfx` CLI option.
- **Mastered `Midnight Acid` default demo (`demos/midnight_acid.loomtrak`):**
  - Rebalanced all 12 instruments (taming overpowering `Loom3 Bass`, lifting
    kick/clap/snare/hats/riser, carving low-mid mud from `Warm Pad`), widened
    stereo panning (low end kept mono), added `G24` global volume headroom
    preserving 100% of Loom3 accents, tightened `I06` acid patch, and opened up
    `MasterFx`. Improved from `-6.6 LUFS / 2.2 LU / ~2,200 near-ceiling hits /
    +0.0176 DC` to **`-12.2 LUFS / 4.2 LU / 0 limiter hits / 0 hard clips /
    +0.0023 DC`** (+11.2 dB brilliance, +12.8 dB air).
- **UI & consistency fixes across editors:**
  - Fixed `"EXPORT AS PROTRACKER MOD"` typo, swapped `F12` `"selected order"` /
    `"step = 4 rows"` labels, Sample Editor `LOOP start+length` readout, clipped
    empty-instrument deck text, truncated drum-kit blurbs in `GRID SETUP` (incl.
    `LO-FI`), zero-pixel gap between `BUFFER` and `REC OFFSET` in Audio Monitor,
    and stale `LOOM3`/`RESEED` copy in dialogs.
  - Moved `Sound Lab` waveform metadata above the preview box and right-aligned
    `INIT [I]`/`RESEED [R]` away from engine tabs.
  - Added vertical scrollbars to **Song / Songs in Folder** and **Grid Column
    Instrument Picker**.
  - Added `v` chevron on the song-title well, kept primary transport label as
    `PLAY` (color-tinted on `GRID`/selection loop), replaced duplicate `ORD` in
    `MODULE` deck with `MFX ON/OFF`, removed duplicate `REC`/`UNDO`/`REDO` from
    Pattern toolbar, unified sample `VOL`/`FIN`/`PAN`/`REL` formatting, clarified
    sidebar `INSTRUMENTS 80 +3G`, suppressed duplicate `[GR]` badges on expanded
    group member channels, shortened `GRID` status hint, and added opposite-lane
    lock dots on `LOOM3 ACID` `CUT`/`RES` bars.
- **Unified song-level scale, 16 built-in scales & Custom Scale Editor:**
  - Unified `scale_root`, `scale`, and `scale_lock` on `Module` across
    `F2 PATTERN`, `JAM`, `F4 GRID`, `LOOM3 ACID`, `F12 SONG`, and `MIDI`
    audition/live recording, persisted in `.loomtrak` (`SCAL` + `CSCL` chunks).
  - Expanded built-in scales from 6 to **16** (preserving indices `0..=5`,
    adding `PHRYGIAN`, `LYDIAN`, `MIXOLYDIAN`, `LOCRIAN`, `HARM MIN`,
    `MEL MIN`, `BLUES`, `HIRAJOSHI`, `WHOLE TONE`, `DIMINISHED`).
  - Added up to **16 custom scales** per song with a dedicated **Custom Scale
    Editor** modal (accessible from `F12 SONG` → `EDIT SCALES` or any scale
    popup's `EDIT SCALES...`): `+ NEW`, `DUP`, `DEL`, inline `RENAME`, `USE`,
    interactive 12-note toggle/audition pads, built-in preset copier, `ALL`,
    `CLR`, `INVERT`, and `HEAR`.
  - Unified all scale selectors onto a single Chord-Type-style scrollable popup
    (`PATTERN` drop-up, `JAM`, `SONG`, `GRID`), added `LOCK`/root/scale
    controls to the Pattern toolbar, `< >` root steppers and safe `FREE PADS`
    to `JAM`, `[` / `]` octave stepping in `JAM` and `LOOM3 ACID`, and
    scale-step `-1`/`+1` transpose + root-relative octave palette in
    `LOOM3 ACID`.
- **Pattern `CH` / group header live solo & `GR` badge fix:**
  - Clicking a `CH` header or channel group header (e.g. `DRUMS`) in
    `F2 PATTERN` **while playing** now keeps the selection frame and exclusively
    solos (and unmutes) that channel or group; clicking it again un-solos back
    to all channels.
  - Fixed the hidden `GR` badge hitbox (`x = 37..55`) on expanded group
    member `CH` headers so clicking over their VU meters no longer jumps into
    `F4 GRID`.
- **Windows release GUI subsystem (`src/main.rs`):**
  - Release builds now run with `#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]`
    so launching from Explorer, Start Menu, or shortcuts no longer opens a
    background Command Prompt; CLI subcommands re-attach via `AttachConsole`.
- **Docs, screenshots & tests:** refreshed screenshots in
  `assets/screenshots/`, updated README, docs, and static MkDocs site; tests:
  **381 passing (219 library + 162 UI)**.

## v1.0.2 (2026-12-25)

Follow-up release fixing the v1.0.1 CI/release build and playback issues.

- **Headless audio retry:** a failed audio open now records `last_error` in the
  retry path, so silent-clock mode reports why output is unavailable and the
  release test suite passes on machines without a sound card (GitHub Linux
  runners).
- **Loom3 acid overrides:** clearing a pattern `Yxx`/`Zxx` cutoff or resonance
  lock on a later unlocked note now returns control to the live knobs, and
  stopping a channel resets leftover locks.
- **GRID page previews:** paging the GRID (including the `LOOM3 ACID` view)
  while a page preview is playing now retargets the loop and playhead to the
  newly shown page instead of looping the old page.
- **Clippy 1.101 compatibility:** simplified the Launchkey device-select
  note guard so CI passes with `-D warnings`.

## v1.0.1 (2026-12-25)

Retro Master FX Rack, Loom3 acid bass engine, Sound Lab rotary knobs,
horizontal `LOOM3 ACID` GRID sequencer, Pattern GRID jump badges, new
`Midnight Acid` startup demo, plus reliability/performance pass over 1.0.0.

- **New default startup demo (`Midnight Acid`):** 12-channel, 126 BPM D-minor
  project showcasing **Loom3 Classic**, **Loom3 Liquid**, **SID Arp**, **BOOM/PUNCH**
  drums, and **ACID SPACE** Master FX (`demos/midnight_acid.loomtrak`, embedded
  as the default startup module). Previous startup demo preserved at
  `demos/neon_circuit.loomtrak`.
- **UI & audio polish:** added **`PLAY L3`/`STOP L3`** and **`PLAY`/`STOP`**
  page-preview buttons before `PLAY PAT` in GRID views, `-1`/`+1` semitone
  transpose in `LOOM3 ACID`, Loom3 vertical-GRID velocity level `7` cap
  (`0x47`), post-drive ~15 Hz DC blocker in `AcidVoice`, and fixed the Inspector
  divider line overlapping `FOLLOW ON`.

- **Retro Master FX Rack (`FX` button on sidebar `MSTR` bar):** zero-allocation
  Drive/Crush (bit depth, sample-rate hold, asymmetric saturation, tone),
  tempo-synced Ping-Pong Delay (smoothed transitions, HF damping), and stereo
  Schroeder/Moorer Reverb (pre-delay, size, damping) with 12 rotary knobs, 6
  presets (`OFF`, `TAPE WARM`, `DUB ECHO`, `DARK HALL`, `CRUNCH BUS`, `ACID
  SPACE`), natural tails on stop, undo/redo, and `.loomtrak` `MFX1`
  persistence. Bypassed by default; runs right before the lookahead limiter so
  live playback and WAV exports match.

- **Loom3 acid bass engine (`SoundModel::Acid`):** zero-dependency
  2×-oversampled 4-pole diode-ladder acid bass synthesizer with PolyBLEP
  sawtooth/square oscillators, non-linear accent (`C38..C40` / vol `48..50`),
  fixed-time RC slide (`3xx` / vol `F0..FF`), asymmetric overdrive, `Yxx`/`Zxx`
  resonance & cutoff automation, 6 presets (70 Sound Lab presets total), and
  smooth live patch updates across sustaining/tied notes.
- **Sound Lab rotary-knob faceplates:** retro pixel-art rotary-knob faceplates
  across all five engines (`SYNTH`, `DRUM`, `FX`, `SID`, `LOOM3`) with vertical
  drag and mouse-wheel control, plus live preview updates as Loom3 knobs turn.
- **`LOOM3 ACID` horizontal 16-step GRID mode:** starter card in `GRID SETUP`
  opening into a 16-step melody view over ordinary top-to-bottom pattern rows,
  with 6 inline live rotary knobs, `NOTE`/`OCT`/`GATE`/`ACC`/`SLD`/`CUT`-`RES`
  (`Zxx`/`Yxx`) lanes, `RAND`/`MUT`/rotate/transpose/clear tools, `STEP`/`ACID`
  view toggle, `Shift+A`/`Shift+S` toggles, vertical-GRID `A`/`S` badges/edge
  bars, and unaccented `0x40` volume default on Loom3 steps.
- **Pattern GRID jump badges & standalone single-channel GRIDs:** single-channel
  GRIDs (like `LOOM3 ACID`) stay as plain standalone channels without an extra
  Pattern group header lane; all GRID instruments show clickable **`L3`**
  (orange) / **`GR`** (cyan) header badges on channel and group headers to jump
  straight to `F4 GRID`.

- **Engine & clone-free editing:** sample PCM is shared through a copy-on-write
  `Pcm` (`Arc<[f32]>`), so cloning a `Module` no longer copies audio (32 MiB
  module clone: µs range instead of ms); the render shadow re-syncs only when
  the module's edit serial changes; undo snapshots share sample buffers and the
  byte budget counts each buffer once. Note-off with an instrument number now
  releases the voice (FT2 order, including EDx), and E6x pattern loops address
  rows past 255.
- **Audio output:** every CPAL sample format is converted (f32/f64/i8..i64 and
  u8..u64), the device's other configurations are tried when its default fails,
  the preferred buffer is back to 1024 frames (512 / 2048 / default fallbacks),
  a dead stream is reported and rebuilt with backoff while the silent clock
  keeps playback moving, and the Audio Monitor gained an output device picker
  (`D`) and a live buffer-size chooser (`B`, AUTO/512/1024/2048/4096), both
  remembered across runs. Stop, pause, end of song and stopped auditions fade
  out instead of clicking.
- **MIDI live recording:** input events carry their arrival time; notes are
  written on the row that was sounding when they were played, with automatic
  output-latency compensation and a persistent **REC OFFSET** (`-`/`+`/`0`).
- **Files & formats:** XM, MOD, `.loomtrak` and WAV writes are atomic
  (temp+fsync+rename with backup fallback); a lossy XM save keeps the song
  marked unsaved and leads to a project save when closing; dropped module
  files open like File > Open; folder previous/next keeps going past unreadable
  files; new songs and loads clear every editor popup; XM stereo samples are
  mixed to mono with scaled loop points, ADPCM and oversized samples are
  reported instead of decoded wrongly; imported audio is pitch-compensated for
  its sample rate; CP437 (XM/S3M/IT) and Latin-1 (MOD) names round-trip
  (`src/text.rs`).
- **Crash recovery:** unsaved work is autosaved every 30 s on a worker thread
  to the user state directory and offered back at the next start; a clean exit
  removes it.
- **File browser & preferences:** type a path with `Ctrl+L` (or click the DIR
  line) and press Enter to navigate or select; bookmarks (`B` or the panel,
  click to go, `x` to remove) persist alongside window size, last folder,
  integer scale, reduced motion, output device and MIDI offset in the user
  settings file.
- **Performance:** idle frames skip rendering, the theme LUT pass and the
  window upload (events still flow at the display rate); visualizer ring
  buffers are only written while shown; channel mixing updates channels in
  place instead of copying them per frame; module loads (including SID import)
  and audio imports decode on worker threads; WAV decoding stops at the sample
  frame cap.
- **Hygiene:** `cargo clippy --all-targets -- -D warnings` and
  `cargo fmt --check` are clean and enforced in CI; tests: **350 (201 library +
  150 UI)**.

## v1.0.0 — 2026-12-25

First **1.0.0** milestone release — major stability, audio/DSP, format safety,
lock-free rendering, workflow UX, documentation and CI overhaul.

- **Lock-free UI/audio decoupling:** wait-free SPSC triple buffers
  (`src/engine/telemetry.rs`) for `AudioSnapshot` and gated `VisTap` frames so
  rendering and theme LUT remapping never hold `Mutex<Engine>`.
- **Native `.loomtrak` v2 container & atomic saves:** length-prefixed
  `[tag:4][len:u32][payload]` chunks with `SIDR` presence bitmask, checked
  arithmetic, atomic temp+rename writes (with Windows backup/rollback) and full
  v1 read compatibility.
- **Audio, DSP & engine fixes:** fixed backwards `fade_tail()` in SID and Sound
  Lab synths; band-limited DC-free Fourier `WAVE_PULSE`; `SID_CHIPS` ordering;
  SID `sr_override` on `note_off()`, `retrigger()` gate edge & `frame_accum`,
  PWM step capping; O(1) sliding-min `LookaheadLimiter` with `NaN`/`Inf`
  sanitization; split `EAx`/`EBx` fine vol slide memory; `3xx`/`5xx`/`EDx`/
  `7xy`/`Txy`/pattern-loop/VU fixes; MIDI `Ignore::Sysex` preserving real-time
  transport bytes; larger RT scratch buffer (16384 floats).
- **Safer format loaders & streaming export:** capped eager sample decoding in
  XM/S3M/IT (with IT2.14/2.15 stream skip, S3M in-place stereo mixdown, and
  XM ADPCM skip); strict WAV `fmt ` & `WAVE_FORMAT_EXTENSIBLE` GUID checks and
  RIFF overflow guards; ID3v2/MP3 validation; MOD 4-ch padding & volume-column
  panning; SID 6502 BCD/ANC/ARR & `$D420..=$D7FF` fixes; `Cell` SID overrides
  migrated from sentinel `u16` to `Option<u8>`; streaming `WavStreamWriter` for
  CLI `loomtrak render`; macOS pass-through `LoomTrakDropView` and hardened
  Windows/X11 drag-and-drop.
- **Retro-preserving display, accessibility & Unicode:** added **High Contrast**
  theme (`--theme high-contrast`, now **9** presets), `--integer-scale` /
  `Ctrl+Shift+L` whole-integer framebuffer scaling with themed borders,
  `--reduced-motion`, OS layout-aware text input via `minifb::InputCallback`,
  and bitmap fallback glyphs for Latin Extended-A, Greek, Hiragana and symbols.
- **Workflow, UI & help polish:** removed the standalone `MANUAL` tab and moved
  the framed two-pane quick-reference manual directly inside **`? F1`**; added
  `Shift+F8` (Panic / All Notes Off), `Ctrl+Shift+U` (clone/make unique
  pattern), `Ctrl+Enter` (jump to cursor instrument), GRID `Ctrl+Delete` /
  `Ctrl+Shift+Left/Right` column ops, dynamic `PLAY`/`GRID`/`SEL` label,
  `PAT XX*` detached indicator, sidebar generator colour dots, status-bar hover
  hints, undo/redo labels, and XM save-lossiness warning. Fixed pressing
  **`Space`** on GRID after pausing a song on Pattern to start the GRID preview
  instead of resuming the paused song.
- **Architecture & CI:** split monolithic `engine.rs`, `synth.rs`, `grid_ops.rs`,
  `input.rs` and `dialogs.rs` into focused directory modules; turned all 64
  Sound Lab presets into a single-source-of-truth `PRESET_TABLE`; added
  `.github/workflows/ci.yml` (`cargo test --locked` on Linux, macOS, Windows)
  and added `s3m`/`it`/`sid` macOS `CFBundleDocumentTypes` in `release.yml`.
- **Docs & screenshots:** updated CLI help, README, User Guide, Reference,
  Help & Tutorial, MIDI guide, and in-app Academy tutorial; regenerated all
  **26** documentation screenshots including a new 3×3 `themes.png` covering all
  9 presets. Suite: **316 tests (175 library + 141 UI)**.

## v0.9.9 — 2026-12-25

- **GRID transport, palette and FX fixes:** **Space** now toggles play/pause
  on GRID (starting the current page preview like `F5`, pausing/resuming in
  place), while `Enter` toggles paint/clear. Leaving GRID or creating/switching
  a GRID instrument stops any older page preview so `Space`/`F5` on Pattern
  starts whole-song playback instead of replaying a page loop. `Shift+F5` is no
  longer a GRID shortcut. The right-click **SOUND PALETTE** follows the current
  membership of the source instrument group, so newly added group instruments
  become selectable paint colors. Fixed the 40-effect FX Assist catalog
  overflowing its panel (now 2 x 20) and GRID FX badges overflowing cells for
  effects above `F` (single-letter XM codes such as `R4F`/`X11`).
- **Instrument list drag-and-drop:** drag instrument rows in the sidebar to
  reorder slots, drop on a group header or inside another group to move between
  groups, or drop on an ungrouped row to remove it from its group. Group ranges
  stay contiguous, pattern cells and GRID columns are remapped so songs sound
  unchanged, drag feedback and `Esc` cancel are shown, and each move is one
  undo step (transport stops when slots move).
- **Expanded deck ORDER lane matrix:** removed the deck CHANNELS panel and
  expanded ORDER across the full right deck width. Each order row is a compact
  MATRIX-style lane grid over all channels (`Pxx` primary, `*Pxx` override,
  `OFF`) with `CHxx` column headers and an interactive horizontal scrollbar
  (plus horizontal wheel). Left-click a lane cell increases its pattern number;
  right-click decreases it (wrapping, primary canonicalisation, `OFF` entry,
  undoable). The vertical order scrollbar, gutter selection/jump and quick
  order buttons remain; the full MATRIX screen is unchanged.
- **Audio stability:** the output stream now prefers a 2048-frame buffer
  (1024/512-frame fallbacks, then device default) with CPAL's ALSA period split
  giving ~11.6 ms periods, preventing ALSA underruns during dense live SID
  playback and UI contention.
- **Save dialog filename editing:** Save/Export filename fields now track a
  text cursor: Left/Right move it, Home/End jump, Delete/Backspace edit at the
  cursor, typing inserts mid-name, and long names scroll to keep the cursor
  visible.
- **Docs/help/tests:** updated contextual help, README, User Guide, Reference,
  golden pixel hashes, and added regression tests for GRID preview/switch
  fixes, FX catalog/cell badge widths, instrument drag-and-drop/remapping, deck
  ORDER lane editing/scrolling, and save-dialog filename cursor movement.
  Suite: **302 tests (166 library + 136 UI)**.

## v0.9.8 — 2026-12-24

- **Pattern selection preview & transport keys:** multi-cell selections in the
  Pattern editor now show a white/yellow frame with a bottom-right **Loop?**
  checkbox; ticking it (or pressing **F5**/**Space**) loop-previews only the
  selected rows and channels, and unchecking it or clearing the selection stops
  the loop immediately. Selecting whole rows (row-number gutter) previews all
  channels for those rows. Switching tabs/editors keeps the selection, loop and
  playback intact instead of restarting the song. **Space** now toggles
  play/pause in place (starting when stopped, pausing/resuming when playing),
  **F5** always starts from the beginning, and **Ctrl+Space** toggles EDIT.
  Arrow-key cursor movement also auditions the cell under the cursor when
  stopped or paused, using the real engine pipeline.
- **F3 layer hub and Sound Lab redesign:** F3 instruments now hold up to 16
  mixed **LAYERS** (audio samples plus generated Synth, Drum, FX and live
  SID layers) with click-to-preview, double-click type-specific editors, header
  `<` / `>` instrument buttons, and mixed audio/generated/SID playback. The
  Sample editor is now a child view of F3 (`BACK [F3]`) and `F4` opens **GRID**
  (`Shift+F5` / `Ctrl+Shift+B` remain aliases). **New** opens a Synth / Drum /
  FX / SID type chooser, **Starter Kit** opens a picker that adds the chosen
  kit sound as an audio layer, and the redundant Sound Lab header button was
  removed. Sound Lab is now context-aware (new instrument, add layer, edit
  layer recipe, edit SID patch, read-only audio view) with explicit New /
  Apply / Save As New / Add Layer actions, recipe persistence in `.loomtrak`
  (`SNDG`) and undo support.
- **ChipTune / SID instrument model:** Sound Lab includes an authentic
  voice-level MOS 6581/8580 ChipTune/SID engine built on the permissive
  MIT-licensed `sidera` core: selectable waveforms and combined waveforms,
  pulse width/PWM LFO, ADSR, filter cutoff/resonance/modes, filter envelope,
  ring modulation, oscillator sync, mod pitch and 6581/8580 PAL/NTSC clocks,
  with live preview, layer recipes, project save/load, and baked XM/MOD export
  fallback. Pattern-level `Yxx` (pulse width) and `Zxx` (filter cutoff)
  automation is available in `.loomtrak` and baked into XM/MOD exports.
- **Expanded Sound Lab presets:** the four engines now provide 64 presets
  (14 Synth, 14 Drum, 12 FX, 24 SID) with a type-filtered browser that shows
  only the active engine's presets, local numbering, scrolling, and click or
  Up/Down select-and-preview.
- **C64 SID/PSID import:** `.sid` files can be imported from the song-title
  dialog (**IMPORT SID [D]**), file browser or CLI. A built-in 6502 player
  captures all three SID voices at the native PAL/NTSC frame rate until the
  real song loop (full tunes, dynamically taller patterns), converts them to
  editable layer-format SID instruments grouped under the song title, and keeps
  exact captured per-row frequency, pulse width, ADSR and control
  (waveform/sync/ring/test) automation plus ring/sync source-oscillator
  frequencies in `.loomtrak` (`SIDA`/`SIDM`/`SIDR`). Imported voices play with
  correct oscillator/modulator phase from song start, keep running through
  rests, mute the internal modulator from audio, never retrigger on mid-note
  waveform changes, and reproduce release-tail choking and zero registers;
  mid-note pitch/frequency updates stay legato. This fixes full-song and
  per-pattern playback for long, loop-heavy C64 tunes. XM exports bake
  multisamples and MOD exports bake an approximate C-4 sample.
- **Docs, help and tests:** contextual F1 help, tutorial, README, User Guide
  and Reference updated for F3 layers, F4 GRID, Sound Lab/SID workflows,
  preset filtering and SID import. Added PSID regression tests
  (including SID register automation and core import flows). Suite:
  **291 tests (162 library + 129 UI)**.

## v0.9.7 — 2026-12-24

- **Pattern click audition with FX:** clicking a cell in the Pattern grid while
  playback is stopped or paused now auditions that channel's note through the
  real pattern engine, so the volume column, effect/parameter (arpeggio,
  vibrato, slides, panning, retrigger, delayed notes, sample offset, ...),
  instrument volume/panning envelopes, auto-vibrato and mixer levels all apply.
  The clicked row is held so its effect/tick state keeps evolving without
  retriggering the note or advancing the pattern; only the clicked channel is
  audible. The preview stops itself after about 1.3 seconds; clicking another
  note switches to it, clicking an empty/effect-only cell stops it, and
  switching tabs or starting playback ends it. Missing instrument numbers
  inherit the channel's last instrument above the clicked row (falling back to
  the selected sidebar instrument), and tone portamento glides from the
  previous note in the channel. Click preview is blocked during active
  song/pattern playback so clicking cells never interrupts playback. Help,
  docs and tests updated; suite: **253 tests (139 library + 114 UI)**.
- **macOS build fix:** corrected the Objective-C ARC bridge cast in the native
  drag-and-drop helper (`src/native/macos_drop.m`) so the macOS universal
  release build compiles cleanly.

## v0.9.6 — 2026-12-24

- **Drag & drop audio instruments (WAV, MP3, FLAC):** drop one or more
  `.wav`/`.wave`, `.mp3` or `.flac` files (or a folder of supported audio
  files) from Finder, File Explorer or a Linux file manager onto the LoomTrak
  window to add them directly as new instruments. MP3 (MPEG Layer III,
  including ID3 tags and LAME gapless metadata) is decoded by the pure-Rust
  MIT/Apache-2.0 `sori-mp3-dec` crate; FLAC by the pure-Rust Apache-2.0
  `claxon` crate; WAV uses the local RIFF parser. Stereo is downmixed to mono
  and decoded audio is capped at the tracker sample limit. The selected slot is
  used first when empty, then free slots in order; each file becomes a
  one-sample instrument mapped to all notes and named from its filename. A
  multi-file drop opens a prompt: **SEPARATELY (S/Enter)** imports each file
  on its own, **GROUPED (G)** also creates a sidebar instrument group named
  after the source folder (contiguous free slots required, with the same
  fallback notice), and **CANCEL (Esc)** cancels; the batch is one undoable
  edit, invalid/unsupported files are listed in a dialog, and dropped audio is
  copied into the module and embedded in `.loomtrak` projects (and XM saves),
  so projects stay self-contained without the original files. Native drop
  backends: X11 XDND overlay registered as the
  top-level window's `XdndProxy` for GTK/Nemo/Qt compatibility, Windows
  `WM_DROPFILES`, macOS `NSDraggingDestination` (Wayland-native minifb sessions
  currently have no external drop hook).
- **Audio import everywhere + multi-select/grouping:** the sample Import
  browser (`Ctrl+I`, Sample `Import...` button and Add Instrument → `IMPORT
  AUDIO AS NEW INSTRUMENT`) now lists `.wav`/`.wave`, `.mp3` and `.flac` files.
  In the Import Audio browser, click selects, Ctrl-click toggles, Shift-click
  selects a range, Space toggles the current row, and Ctrl+A marks every audio
  file; Enter or Import confirms all marked files. Add Instrument import
  creates one new instrument per selected file and offers a `GROUP IMPORTED`
  toggle (`G`): when enabled, imported instruments are placed in a sidebar
  instrument group named after the folder (contiguous free slots required,
  with a notice if grouping cannot be applied), in one undoable step. Ctrl+I /
  Sample import multi-selection adds all marked files as samples to the
  current instrument. Only permissive MIT/Apache-2.0 dependencies were added
  (`sori-mp3-dec`/`sori-mp3-core`, `claxon`).
- **Delete instrument shortcut:** pressing `Del` with an instrument selected
  in the sidebar INSTRUMENTS list now opens the same removal confirmation as
  the `-` button. Clicking the list focuses it on any screen; clicking
  elsewhere returns Delete to the active editor. On the Instrument screen
  (`F3`) it also works without clicking the list when no envelope point is
  selected (a selected envelope point still receives Delete first).
- **Theme dropdown:** clicking the top-bar **THEME** button now opens a popup
  listing all eight colour presets right below it (current preset marked with
  `*`, hover highlight) instead of cycling one preset per click. Choose with a
  click or `Up`/`Down` + `Enter`; `Esc` or clicking outside closes it, and
  `Ctrl+Shift+T` still cycles quickly. Selecting a preset applies and persists
  it immediately and closes the popup.
- **Pattern chord-type drop-up:** clicking the chord-type button in the Pattern
  toolbar (showing `MAJOR`, `MINOR`, `DIM`, `SUS4`, `SUS2`, `MIN7`, `MAJ7` or
  `OCTAVE`) now opens a drop-up menu above the toolbar with all eight types and
  the current type marked `*`, instead of cycling one type per click. Hover
  highlights a row; clicking selects it and closes the menu. `Up`/`Down` +
  `Enter`, `Esc`, clicking outside, and switching tabs are handled like the
  other dropdowns; `Ctrl+Shift+H` still cycles quickly.
- **Scale dropdowns:** clicking the **SCALE** value in the GRID note & scale
  picker (or the scale button in Live Jam) now opens a dropdown list of all six
  scales with the current scale highlighted, instead of stepping/cycling one at
  a time. Hovering highlights a row; clicking selects it and closes the menu
  (GRID keeps the note picker open so notes update immediately; Jam applies the
  scale immediately). In Jam, `Up`/`Down` + `Enter` navigate the menu, `Esc` or
  clicking outside closes it, and `v`/`^` on the button shows its state.
- **Docs, help and tests:** contextual help, User Guide, Reference and README
  updated for the theme/scale/chord-type dropdowns, audio import/drops, and
  multi-select/grouped imports; UI tests cover opening/hovering/selecting/
  toggling/closing dropdowns, dropping WAV/MP3/FLAC files (and folders) into
  instruments with self-contained `.loomtrak` persistence, importing MP3/FLAC
  through the file browser, multi-select imports with grouping, sample-batch
  import, multi-file drop grouped/separately/cancel prompt, and fragmented-slot
  grouping notices; library tests decode generated MP3/FLAC fixtures,
  ID3-prefixed FLAC and reject corrupt files; unit tests cover `text/uri-list`
  parsing. Suite: **248 tests (135 library + 113 UI)**.

## v0.9.5 — 2026-12-23

- **Interactive F1 contextual help:** map pins and numbered guide rows in the
  contextual help overlay are now clickable and open a deeper detail page with
  expanded explanation, "HOW TO USE" steps, related areas, full shortcuts and
  a TIP. Click related entries to move between detail pages, press `1-9` to
  jump straight to a guide item, and use `Esc`/`Backspace` to step back to the
  topic map (a second `Esc` closes; `F1` closes from anywhere). Mouse wheel and
  arrow keys walk related entries while a detail page is open.
- **Tab-aware F1 help and Arranger/To Pat guidance:** the overlay always
  records the active tab, including when a dialog supplies the topic, shows
  `opened from <tab>` in the header, and offers **TAB HELP** to jump to the
  underlying tab's guide without closing the dialog. Every main tab has rich
  detail pages, including a full Arranger explanation of slots, lanes
  (`Pxx` / `*Pxx` / `OFF`), **Pick**, and **To Pat (U)** baking the selected
  slot into a new unique pattern and clearing its lane overrides.
- **Help map alignment:** every map pin now matches its numbered guide item.
  The GRID **5 STATUS BAR** pin opens the Status bar detail (not Paint/note/FX),
  and JAM pins align for Jam panel, Scale lock, Sidebar and Status bar. Added a
  unit test enforcing pin/item alignment across all topics.
- **Docs, help and tests:** contextual help topics/maps, User Guide, Reference
  and Help & Tutorial pages updated; unit and UI coverage added for every help
  detail page, clicking map/legend entries, keyboard drill-down/back, clicked
  top-tab F1 targeting, dialog `TAB HELP` origin switching and map pin
  alignment. Suite: **234 tests (129 library + 105 UI)**.

## v0.9.4 — 2026-12-23

- **GRID sound palette & paint colors:** right-click on the GRID editor opens a
  floating **SOUND PALETTE** popup near the pointer with one colored swatch per
  instrument bound to the GRID's columns. Hover a swatch to audition that
  instrument, click it to select that paint color and close the popup
  (right-click/Esc/click outside cancels without painting), then paint cells
  with it. Lit cell bars, borders and column-header tints use the instrument's
  stable derived color, and the selected-column strip shows the active `PAINT`
  slot/name + chip.
- **Multi-instrument channels:** each step stores its instrument in the
  ordinary pattern cell, so one channel/column can hold several instruments.
  Clicking an empty cell paints the selected color; clicking a lit cell that
  already matches the selected color+pitch selects/keeps it for editing;
  clicking a lit cell with another color/pitch repaints it while keeping note,
  velocity and effect; double-click clears it. Drag paints a stroke with a
  single undo step; piano note entry on new cells uses the active paint color;
  copy/paste and rhythm transforms carry each hit's instrument. Playback and
  XM/MOD export keep working unchanged. Palette membership follows the column
  defaults, so PICK updates it automatically without new project state.

- **GRID note & scale picker:** the new **NOTE** button opens a visual note/scale
  popup for the active GRID: choose key root (C..B) and scale (Chromatic, Minor,
  Major, Dorian, Penta Min/Maj) with steppers, page two octaves, hover notes to
  audition the active paint sound at that pitch, and click a note to set the
  pencil pitch (AUTO follows the column root). Piano keys snap to the active
  scale, pitched paint is note-aware (same color + different note repaints the
  pitch), and the key/scale persists per GRID in `.loomtrak` projects
  (backward-compatible with older `GRID`/`GRDS` chunks).
- **GRID FX Assist:** the new **FX** button (or `Shift+Enter`) opens the existing
  FX Assist editor for the selected GRID cell, including effect-only cells, with
  Apply Next advancing step-by-step through the GRID page. Effect codes render
  as compact cell badges and in the selected-cell info strip (`STEP C-4 FX ...`),
  fields are preserved while painting, and `GridStepData` now carries effect/param
  so copy/cut/paste, rotate, flip, mirror and duplicate move FX with hits.

- **GRID click-select & double-click clear:** a single click on a lit GRID cell
  that already matches the selected sound/pitch now selects and keeps it so it
  can be edited for FX/note/velocity without deleting it; a double-click (400 ms
  on the same cell) removes the cell as one undoable `GRID clear`. Single-click
  painting/repainting and `Space`/`Enter` toggle behavior are preserved.

- **GRID OFF note in the note picker:** the note/scale picker gains an **OFF**
  button for key-off cells (red `OFF` badge, clears instrument/volume, keeps
  FX). OFF cells count as GRID cells, carry through copy/paste and transforms,
  convert back to real notes when painted over, and can be cleared with
  double-click.
- **FX Assist audio preview:** FX Assist now auditions the draft effect/param
  non-destructively via an engine cell override looping the target row on the
  target channel only (nothing written until Apply). Effect/parameter changes
  auto-preview a short ~1.3 s loop (AUTO on by default, `A` toggles, live
  updates while dragging), `TEST`/`Space` toggles a continuous loop, and
  closing/Apply/Clear stops it. Empty/effect-only cells synthesize a preview
  note from the GRID column root + default sound (Pattern: C-4 + selected
  instrument).

- **GRID column-edit safety:** adding/removing GRID columns now clears stale
  selection, clipboard, drag and double-click state (preventing clicks from
  pasting old blocks or highlighting unrelated cells after the span changes),
  and `+ COL` uses the active palette paint color when set, falling back to the
  selected instrument.
- **Docs, help and tests:** GRID contextual help, footer hints, User Guide,
  Reference, README and docs site pages updated for the sound palette popup,
  note/scale picker with OFF, FX Assist preview, click-select/double-click
  clear and column-edit safety. Added unit and UI coverage for palette
  painting/drag undo, note/scale snapping/OFF/persistence, FX transforms and
  Apply Next, non-destructive FX preview (AUTO/TEST/Space), double-click clear
  and column-add state reset. Suite: **230 tests (126 library + 104 UI)**.

## v0.9.3 — 2026-12-23

- **GRID as a non-destructive view over channel lines:** attaching a GRID
  instrument no longer clears pattern cells, rewrites existing channel groups
  or resets arranger lane overrides. Existing notes in the channel span appear
  as steps, and velocity/piano edits preserve existing instruments. A matching
  collapsible Pattern channel group is added when the span is free of existing
  groups and stays in sync as columns extend/detach.
- **Multiple GRID instruments:** each sidebar instrument group/kit becomes one
  GRID instrument/unit; several can coexist over non-overlapping channel spans.
  Setup lists existing GRIDs as clickable tabs, `+ GRID` reopens setup from the
  editor, and editor `<`/`>`/`Tab`/`Shift+Tab` or Left/Right at grid edges
  switch instruments in channel order. GRID-only preview filters the active
  instrument's channel range.
- **Columns extend/detach non-destructively:** `+ COL` attaches the next
  channel (existing or appended) and `- LAST` detaches a column without deleting
  channels or their data; removing the final column removes the GRID instrument.
- **Persistence:** multiple GRIDs serialize to a trailing `GRDS` list chunk;
  single-GRID projects keep the legacy `GRID` chunk and older projects still
  load.
- **Docs, help and tests:** GRID setup/editor, contextual help, User Guide,
  Reference, README and changelog updated for multiple non-destructive GRID
  instruments; unit and UI coverage added for non-destructive attach, multiple
  GRID navigation/preview, column extend/detach and `GRDS` persistence. Suite:
  **220 tests (120 library + 100 UI)**.

## v0.9.2 — 2026-12-22

- **GRID expression:** every GRID hit now carries a per-step **velocity** level
  1–8 stored in the XM volume column (`0x10 + level*8`; full is implicit, no
  volume byte) and rendered as cell bar width. `-`/`=` lower/raise the cursor
  step or every lit step in the selection, and copy/cut/paste carries notes and
  velocities. **Piano keys** write real notes into the cursor step (`[`/`]`
  changes octave; pitched cells show their note name), and the **ROOT** button
  latches a per-column default/root note (persisted in the `.loomtrak` `GRID`
  chunk; older projects load C-4 roots). All values stay ordinary pattern data
  and export to XM/MOD normally.
- **GRID rhythm tools:** `Ctrl+E` opens a generator dialog with **EUCLIDEAN**
  (pulses/cycle/rotate, tiled per column) and **RANDOM FILL** (density 1/8–8/8)
  modes. Direct shortcuts target the selection or current column × page:
  `Ctrl+Up`/`Ctrl+Down` rotate in time, `F` flips time, `O` inverts on/off,
  `Ctrl+Left`/`Ctrl+Right` mirror columns, and `Ctrl+D` duplicates the block to
  the next page and selects it. Every operation skips foreign pattern events and
  is one undo step.
- **Docs, help and tests:** GRID footer hints, contextual F1 help, User Guide,
  Reference, README, docs site and credits updated. Added six library unit
  tests and three UI integration tests covering velocity/notes/root latching,
  generator dialog flows, transforms, duplication and undo. Suite: **217 tests
  (118 library + 99 UI)**.

## v0.9.1 — 2026-12-22

- **GRID beat copy/paste:** `Shift`+drag (or `Shift`+arrows) selects a
  rectangular block of GRID steps without toggling them, highlighted blue/cyan.
  `Ctrl+C`/`Ctrl+X` copy/cut the on/off beat pattern and `Ctrl+V` pastes at the
  cursor; after copying, a plain left click on another cell pastes the block
  anchored there: on steps write `C-4` + destination column instrument, off
  steps clear matching destination hits while leaving unrelated events alone,
  and the selection follows the pasted block so clicks keep stamping until
  `Esc`. Paste clips to the current 16-step page and last column, is one
  undoable `GRID paste` pattern edit when cells change, and `Esc` clears the
  selection before leaving the screen.
- **Docs, help and tests:** GRID footer hints, contextual F1 help, User Guide,
  Reference, README and docs site updated for beat selection/copy/paste; added
  two integration tests covering Shift-drag selection, copy/cut,
  click-to-paste, undo/redo, repeated stamping, keyboard selection, page
  clipping and Esc. Suite: **208 tests (112 library + 96 UI)**.

## v0.9.0 — 2026-12-22

- **GRID step sequencer (`Shift+F5` / `Ctrl+Shift+B` / `S-F5 GRID` tab):** a
  generic 16-step drum/trigger grid over ordinary pattern channels, laid out
  like a tracker: instruments are columns left-to-right and time runs
  top-to-bottom. Create it from any sidebar instrument group or one of five
  built-in procedural drum kits (`BOOM`, `PUNCH`, `LO-FI`, `ELECTRO`,
  `CRUNCH`, adapted from **ShAIWhisperer's LoomTrak fork (MIT)** with credit).
  Every column owns a distinct channel in a matching channel group; default
  kits put Kick leftmost and Cymbal rightmost.
  - **Setup:** select the target start channel with **GRID CHANNELS**
    (`<`/`>` or Left/Right; `AUTO`/Home resets). Occupied channels are
    overwritten — pattern cells cleared across all patterns, arranger lane
    overrides reset to Primary, and overlapping channel groups trimmed or
    replaced. Starts past the module grow empty channels; ranges past CH32 are
    refused; creation is one undoable module snapshot.
  - **Editor:** click a step to toggle an ordinary `C-4` note + the column
    instrument in the current pattern (undoable; existing unrelated effects
    preserved). Headers show `CHxx-II` (channel + instrument slot); headers,
    `PICK` or `I` open a 128-slot instrument picker that remaps that column's
    hits. `+ COL`/`Insert` appends a column/channel at the end and `- LAST`/`Del`
    removes only the last one (minimum one column, tail-only to keep channels
    aligned); 16-row pages (`PgUp`/`PgDn`/wheel) cover bars; ten columns fit at
    once with horizontal scroll; `NEW PAT` starts a fresh pattern/order.
  - **Preview:** while on GRID, `F5` / top-bar `PLAY` loops only the current
    16-step page with only GRID channels audible; `F6` / top-bar `PTN` / the
    **PLAY PAT** button loops the full current pattern with all channels;
    `F7` plays the song from the cursor; `F8`/STOP ends the preview.
  - **Persistence:** `.loomtrak` stores the device in a trailing `GRID` chunk
    alongside `GRPS`/`IGRP`; XM/MOD export keeps the resulting channels/notes
    and drops the binding. `--screen grid` opens the screen headlessly.
- **Pattern channel groups (`.loomtrak` `GRPS` chunk):** non-destructive,
  collapsible groups of contiguous Pattern-editor channels. `Ctrl+G` groups the
  selected channel block (or cursor channel); header lanes show `v`/`>`
  arrows; click a header or press `Enter`/`Space`/`Ctrl+Shift+G` to fold,
  `R` to rename, `Delete`/`Backspace` to ungroup. Collapsed members are hidden
  and skipped by editing/navigation; the horizontal bar scrolls lanes (`LN`
  label). Expanded members get accent tints, left stripes/rails and the group
  lane has a live aggregate LED meter while playing. Expanding/collapsing keeps
  the group header and revealed member lanes in view; edits/renames/removals
  are undoable, collapse is view state, and XM/MOD export ignores groups.
- **Sidebar instrument groups (`.loomtrak` `IGRP` chunk):** collapsible groups
  of contiguous instrument slots created from a Shift-click range with `Ctrl+G`
  on F3 (range priority on other screens), with toggle/ungroup and direct
  rename by double-clicking a group header in the INSTRUMENTS list from any
  screen, accent-tinted headers/rows, lane numbering (`INSTRUMENTS LN …`), and
  collapsed-member skipping in `Ctrl+Up/Down` and sidebar wheel browsing. The
  Neon Circuit demo ships with expanded `DRUMS` (01–04), `SYNTH` (05–07) and
  `ACCENTS` (08–09) groups; groups are independent of channels and ignored by
  XM/MOD export.
- **INSTRUMENTS sidebar add/remove and select-to-preview:** the panel header
  now has **+** and **-** buttons. **+** opens the **Add Instrument** chooser:
  new blank slot (`Enter`/`N`), import WAV as a new instrument (`W`), Starter
  Kit (`S`, with replacement confirmation and overlapping-group cleanup), or
  the five default drum kits (`1`–`5`, instruments + sidebar group only, no
  channels/GRID; duplicate names get a ` 2` suffix). **-** clears the selected
  instrument after confirmation (samples/map/envelopes; pattern notes stay)
  and is undoable. Clicking a sidebar instrument row selects and previews its
  C-4 mapped sample (or first non-empty) and double-clicking the row renames
  the instrument directly from the list (undoable; any screen); clicking a
  sample cell in F3 also previews/restarts it, while Shift-click range selection
  stays silent.
- **Pattern selection playback:** drag-select a Pattern block (or use
  `Shift+Arrows`) and click **PLAY SEL** or right-click inside the grid to
  loop-preview only the selected rows/channels; channels outside the selection
  are filtered from audio (mute still applies). `F8`/STOP ends it and normal
  playback clears the filter.
- **F4 sample preview button and edit auditioning:** the Sample editor header
  has **PLAY [Space] / STOP [Space]** for the selected sample with the live
  waveform playhead; Space and piano keys also audition. Destructive sample
  edits restart an active preview from the start; sample prev/next arrows keep
  auditioning the new sample; deleting a sample or starting playback stops any
  stale preview voice.
- **Song title dialog and folder loading:** clicking the top-bar title opens
  the **SONG / SONGS IN FOLDER** dialog for saved and unsaved modules with
  **OPEN...** (`O`), **NEW SONG** (`N`, confirms unsaved edits), **SAVE** (`S`,
  quick-save), **SAVE AS XM** (`A`), **SAVE PROJECT** (`P`), **EXPORT WAV**
  (`W`), **EXPORT MOD** (`M`) and **PAT WAV** (`T`) beside the folder song
  list, INFO (`I`) and CLOSE (`Esc`). Unsaved songs still list supported songs
  from the last folder; clicking a row loads it with the usual unsaved prompt
  and auto-play behavior. Save/Export file dialogs also include **Load Song**
  (`F9`) to switch the same dialog to Open mode in place.
- **Deck ORDER quick controls:** footer buttons `+`/`-` add/remove orders,
  `N` creates a new pattern + order, and `P-`/`P+` assign the previous/next
  pattern to the selected order (same behavior/undo as F12).
- **Review fixes:** scoped sidebar instrument-group shortcuts to the Instrument
  screen so a selected header cannot hijack Pattern/Sample keys; tightened
  drum-kit free-slot detection so configured envelope/map-only instruments are
  never overwritten; unique names for duplicate kits; Starter Kit drops/trims
  overlapping sidebar groups; channel-count changes clamp group ranges; GRID
  creation clears stale selections and preserves pattern row/channel alignment
  on column removal; sample/kit/selection edge cases covered by regression
  tests.
- **Docs, help and tests:** updated contextual F1 help, MANUAL hints, tutorial
  text, CLI help, README, User Guide, Reference and docs site; refreshed all
  screenshots and added GRID setup/editor, channel/instrument groups, Add
  Instrument and song dialog screenshots. Suite: **206 tests (112 library + 94
  UI)**.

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
