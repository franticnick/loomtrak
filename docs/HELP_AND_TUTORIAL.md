---
title: Contextual Help & Guided Tutorial
description: How LoomTrak's F1 visual contextual help, dialog ? buttons, in-overlay MANUAL reference and LoomTrak Academy tutorial work.
---

# Contextual Help & Guided Tutorial

LoomTrak has three layers of built-in help, designed to explain every detail
right where you need it:

| Layer | Open it with | Best for |
|---|---|---|
| **Contextual visual help** | `F1`, top-bar `? F1`, or **`?`** in any dialog | Understanding the exact screen or dialog in front of you |
| **In-overlay MANUAL** | Click **`MANUAL`** inside `? F1` | A full key, mouse and effect cheat sheet without leaving your editor |
| **LoomTrak Academy** | `Ctrl+T` | A guided, 10-lesson interactive tour |

---

## Contextual visual help (`F1` / `?`)

![Contextual help overlay on the Pattern screen](../assets/screenshots/context-help.png)

Press **`F1`** on any of the 10 main screens, click the top-bar
**`? F1`** button, or press **`F1`** / click the **`?`** button in the
top-right of **any dialog**. A Bitwig-inspired overlay opens on top of the
current screen/dialog without changing anything underneath.

### What the overlay shows

- **SCREEN MAP (left):** a schematic of the current screen/device with numbered
  yellow pins marking each region. Small blocks such as `JAM`, `MSTR`, `PRESETS`
  or `SLIDERS / -+ / CHIPS` map directly to the numbered guide. **Every pin and
  guide row is clickable** and has a `>` affordance.
- **KEY SHORTCUTS (left):** the most useful keys and mouse actions for that
  context, each with a one-line description.
- **Summary (right):** a one-line tagline and a short paragraph explaining what
  the screen/dialog is for.
- **Numbered guide (right):** one entry per pin — what the region does, how to
  interact with it, and important details specific to that screen/dialog.
  Clicking a row (or pressing `1`–`9`) opens its **detail page**.
- **Detail pages:** each clicked region expands into a deeper article with a
  **DEEP DIVE** explanation, **HOW TO USE** steps, a **TIP**, a clickable
  **RELATED AREAS** list, and full topic shortcuts. The Arranger detail
  includes a complete explanation of **To Pat** (baking a slot's lanes into a
  new unique pattern and clearing overrides). Press `Esc`/`Backspace` to return
  to the topic map, `Left`/`Right` or the wheel to walk related entries, and
  `F1` to close the overlay.
- **Header:** `? CONTEXT HELP - <topic>` with `TOPIC 01/10` (or `/11` when
  opened over a dialog) on the right. The header shows `(opened from <tab>)`
  when a dialog is providing the topic, and the overlay always starts from the
  active tab/dialog.
- **Footer:** `< PREV`, `NEXT >`, and `CLOSE [F1]`; on screens, **`MANUAL`**
  and **`TOUR`** shortcuts appear too. Detail pages and the full manual view
  add **`BACK [Esc]`**; over a dialog a **`TAB HELP`** button switches to the
  underlying tab's guide without closing the dialog.

### Opening, navigating and closing

| Action | Keys / controls |
|---|---|
| Open help for the current screen/tab | `F1`, top-bar `? F1` |
| Open help for the current dialog | `F1` while the dialog is open, or click its **`?`** button |
| Next / previous topic (overview) | `Right`/`Down`/`PgDn` or `NEXT >`; `Left`/`Up`/`PgUp` or `< PREV`; mouse wheel |
| Open a region's detail page | Click a map pin or guide row, or press `1`–`9` |
| Navigate related details | Click a **RELATED AREAS** row; `Left`/`Right`/`Up`/`Down`/wheel |
| Back to the topic map | `Esc` or `Backspace`, or **`BACK [Esc]`** |
| Close help and return | `F1` (closes from map or detail); `Esc` from the topic map; `CLOSE [F1]` |
| Switch to underlying tab help | **`TAB HELP`** footer button when a dialog provides the topic |
| Open the full MANUAL view | `MANUAL` button inside `? F1` (available when no dialog is underneath) |
| Open LoomTrak Academy | `TOUR` button (available when no dialog is underneath) |
| Cycle through screens | Prev/Next visits Pattern, Instrument, Sample, Orders, Arranger, Jam, GRID, Manual, Tutorial, Visualizer; a dialog topic is appended when help was opened over a dialog |

- **Your state is preserved.** Opening help over a screen never changes the
  screen; opening help over a dialog keeps the dialog and all unsaved input
  underneath. Closing help returns to it exactly as it was.
- **Current tab is always respected.** F1 captures the active top tab (even
  when a dialog is open, the header records `opened from <tab>` and `TAB HELP`
  jumps to that tab's guide).
- **Underlying controls are blocked.** Only the help overlay's own controls
  (map pins, guide rows, related entries and footer buttons) are clickable
  while it is open; MIDI/Launchkey input and piano notes are ignored so nothing
  is accidentally played or recorded.
- **Playback is not stopped.** Contextual help only stops preview voices; song
  playback and recording state stay as they were. Sound Lab and other previews
  are silenced when help opens.

### Covered topics

**Screens:** Pattern, Instrument, Sample, Orders, Arranger, Live Jam,
GRID (including grid-only page preview via PLAY/F5), Manual, Guided Tutorial,
Visualizer.

**Dialogs:**

- File dialogs: Open module, Import SID, Save XM, Save `.loomtrak` project,
  Export WAV, Export MOD, Export MIDI, Import audio (WAV/MP3/FLAC); Save/Export dialogs include **Load Song** / `F9` to
  switch to Open mode in the same dialog
- Export MIDI scope dialog (Song / Pattern / Selection + current-channel filter)
- Mix Analysis report (MIX / SPECTRUM / MASKING / CLIPPING / STEMS / ARRANGE tabs)
- Routing & Automation (CHANNELS / BUSES / AUTOMATION / MACROS tabs, MIDI learn)
- Master FX Rack (Drive/Crush, Delay, Reverb, presets and per-knob MIDI learn)
- FX Assist
- Pattern Tools
- Sound Lab (Synth/Drum/FX/ChipTune-SID)
- Exporting WAV progress dialog
- Lane Source picker
- GRID instrument picker and GRID generator dialog (use the GRID help topic)
- Add Instrument chooser (Sound Lab, new blank, audio, Starter Kit, LOOM3 preset picker, drum kits)
- Song / Songs in Folder dialog (Open/Import SID/New/Save/Save As/Project/Export + folder list)
- Song Info
- Audio Monitor & Limiter
- Record Audio (input capture)
- Render to Sample (pattern/channel/song offline bounce)
- Confirm, Text Prompt and Message dialogs

Each dialog's top-right **`?`** button uses the same hot-corner convention, so
you can open dialog-specific help without leaving your work. F1 while a dialog
is open does the same thing; F1 or Esc then closes help and returns to the
dialog.

!!! tip "Headless screenshot"
    `loomtrak --screenshot help.ppm --screen pattern --dialog help` renders the
    contextual overlay for any selected `--screen`.

---

## Full MANUAL (inside `? F1`)

![MANUAL key reference screen](../assets/screenshots/help.png)

Open **`? F1`** on any main screen and click **`MANUAL`** in the footer to
switch the overlay to the full static key reference without changing your active
tab, cursor or scroll position. (The CLI `--screen help` flag still renders
this layout directly for headless screenshots.)

It collects:

- Global keys (playback incl. `Shift+Space` restart, `Shift+F8` panic, files,
  export, undo, tools, Sound Lab, tutorial, MIDI rescan, `Ctrl+Shift+L`
  integer scaling);
- Mouse behavior for every screen and sidebar (including the selection frame's
  `Loop?` checkbox and `▼`/`▲` transpose buttons);
- Pattern editing, block selection, row-number whole-line selection, copy/paste
  scopes, Pattern Tools, selection frame Loop? checkbox + F5 loop preview and
  transpose buttons (scale-step when `LOCK` is on, Shift+click for octaves),
  PLAY SEL selection loop preview (auto-arms Loop?), clone pattern (`Ctrl+Shift+U`), jump to
  instrument (`Ctrl+Enter`) and chord shortcuts;
- Piano key mapping and volume-column commands;
- Effect letters and parameter examples;
- GRID column operations (`Ctrl+Delete` remove selected column,
  `Ctrl+Shift+Left/Right` reorder selected column);
- Window/resize, sidebar, engine/export and file/CLI reminders;
- The top-bar **THEME** button opens a dropdown to choose among the nine
  built-in colour palette presets including **High Contrast** (`Ctrl+Shift+T`
  anywhere still cycles).

Press **`BACK`**, **`Esc`** or **`Backspace`** to return to the contextual
topic map, or **`F1`** to close the overlay completely.

---

## LoomTrak Academy (`Ctrl+T`)

Press **`Ctrl+T`** anywhere outside a text prompt to open the interactive
10-lesson tour. It remembers the current lesson while LoomTrak is running, so
you can return with `Ctrl+T` after trying something in an editor.

| # | Lesson | What it teaches | OPEN target |
|---:|---|---|---|
| 1 | Welcome to LoomTrak | Layout, sidebar, how to navigate the tour | Pattern |
| 2 | Listen and move around | F5/F6/F7/F8 transport, Space play/pause, Shift+Space restart, playback follow | Pattern |
| 3 | Enter notes in Pattern | Piano keys, edit step, row insert/delete, EDIT vs REC, chord/toolbar | Pattern |
| 4 | Blocks, copy and transpose | Block selection, copy scopes, track copy/paste, Pattern Tools (incl. Humanize/Groove), frame transpose buttons (Shift+click octave) | Pattern |
| 5 | FX Assist: no hex typing | Effect picker, sliders, chips, presets, apply/apply-next | Pattern |
| 6 | Instruments and samples | Envelopes, sample editor (Record/Render, Trim/Slice), Starter Kit, Sound Lab, audio import | Instrument |
| 7 | Orders and the Arranger | Order list, song settings, Song Arranger lanes and To Pat | Arranger |
| 8 | Live Jam and the mixer | Clip queue/launch, scale lock, mixer faders and MSTR | Jam |
| 9 | Files, projects and export | Open/save, song title dialog, `.loomtrak` projects, MOD/WAV export, Song Info | Orders |
| 10 | Dual engine and next steps | XM-LIN vs PT-AMI and where to go next | — |

### Tutorial controls

| Input | Action |
|---|---|
| `Left` / `Right` (or `Up`/`Down`, `PgUp`/`PgDn`) | Previous / next lesson |
| `Enter` / `Space` | Next lesson (or finish at the last lesson) |
| `Home` / `End` | First / last lesson |
| `OPEN <TARGET>` button | Jump to the editor described by the lesson |
| `EXIT TOUR` or `Esc` | Exit to the Pattern screen |
| `Ctrl+T` | Open the tour, or return to the remembered lesson / close it |
| `F1` | Open contextual help for the tutorial screen |

Lessons open in a clean layout with a title, explanation, **TRY IT** steps and
a **KEYS** strip. Finishing the last lesson returns to Pattern with a
completion message.

---

See also: [User Guide](USER_GUIDE.md) · [MIDI & Launchkey](MIDI_AND_LAUNCHKEY.md) ·
[Reference](REFERENCE.md)
