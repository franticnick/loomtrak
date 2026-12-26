# AI Assist, MCP Server, Welcome & Updates

LoomTrak includes a built-in **AI Assist** VGA panel, a **Model Context
Protocol (MCP)** server for external coding/music agents (headless **or** live
GUI), a **startup Welcome dialog** with templates, and a lightweight
**SHA-256-verified update checker**.

---

## 1. MCP Server (`loomtrak mcp`)

LoomTrak exposes **42 music-semantic tools** over standard JSON-RPC 2.0 MCP
(`stdio`), letting external agents (Antigravity, Claude Desktop, Cursor, Codex,
etc.) inspect songs, compose patterns with readable note names (`C-3`, `F#4`,
`OFF`), manage scales, build `GRID`/`LOOM3 ACID` riffs, dial in `Master FX`,
analyze offline audio, and export WAV/MOD/project files.

### Headless mode

Works with no display or audio device — ideal for batch composition, mixing
analysis, and CI scripts:

```bash
# Start with a fresh 4-channel module
loomtrak mcp --new

# Open an existing song or project
loomtrak mcp --file demos/midnight_acid.loomtrak
```

If neither `--new` nor `--file` is passed, the server opens with the built-in
demo song.

### Live GUI mode (`--live`)

When the LoomTrak GUI is running, it opens a **loopback-only** TCP bridge on
`127.0.0.1:<random-port>` secured with a per-session random 32-hex token stored
in:

- **Linux:** `$XDG_STATE_HOME/loomtrak/live-mcp.json` (or `~/.local/state/loomtrak/live-mcp.json`)
- **macOS:** `~/Library/Application Support/loomtrak/live-mcp.json`
- **Windows:** `%APPDATA%\loomtrak\live-mcp.json`

The discovery file is written with mode `0600` on Unix and removed cleanly when
LoomTrak exits. Connect an MCP client to the running tracker with:

```bash
loomtrak mcp --live
```

Every mutating live MCP call pushes a labeled undo snapshot (`"MCP edit"`), so
you watch changes appear live in the tracker and can revert any step with
++ctrl+z++.

### Example MCP client configuration

```json
{
  "mcpServers": {
    "loomtrak": {
      "command": "/path/to/loomtrak",
      "args": ["mcp", "--live"]
    }
  }
}
```

Replace `"--live"` with `"--new"` (or `["mcp", "--file", "/path/to/song.loomtrak"]`)
for headless editing.

### Available MCP tools

| Category | Tool | Purpose |
|---|---|---|
| **Inspect** | `get_song_summary` | BPM, speed, channels, scale, patterns, orders, grids, FX state |
| | `list_scales` | All 16 built-in scales plus custom scales in this song |
| | `list_instruments` | Instrument slots, names, sample/SID/acid flags |
| | `get_instrument` | Inspect 1-based slot mix, envelopes, and LOOM3/Sound Lab/SID knobs |
| | `list_presets` | Search built-in Sound Lab synth/drum presets |
| | `list_effects` | All tracker FX codes (`0..Z`, `E1..EE`, `X1/X2`, `Y/Z` LOOM3) |
| | `get_pattern` | Non-empty cells with readable note names (`C-4`, `OFF`, etc.) |
| | `get_matrix_orders` | Song order slots and per-channel `*Pxx` / `OFF` overrides |
| | `get_master_fx` | All Master FX bus parameters |
| | `analyze_audio` | Offline render (optional `start_order`) → peak/RMS/crest dB, DC, clips, stereo width/correlation, 6-band FFT energy, spectral centroid & per-channel levels |
| **Song & Scale** | `new_song` | Create a fresh module (`channels`, `name`, `bpm`, `speed`) |
| | `load_song` | Load `.loomtrak`, `.xm`, `.mod`, `.s3m`, `.it`, or `.sid` |
| | `save_song` | Save lossless `.loomtrak` or `.xm` |
| | `set_song_meta` | Update title, BPM, speed, channels, linear flag, scale/root/lock |
| | `add_custom_scale` | Create (and optionally apply/lock) a custom scale |
| **Compose** | `create_pattern` | Add an empty pattern and optionally append to orders |
| | `set_pattern_notes` | Write notes/FX with human note names + optional `snap_to_scale` |
| | `set_matrix_slot` | Update primary pattern and lane overrides (auto-extends up to 256 slots) |
| | `set_matrix_orders` | Replace the full Matrix/order sequence in one call |
| | `delete_matrix_slot` | Delete a Matrix/order slot and shift lane overrides |
| | `create_grid_kit` | Attach a built-in drum kit GRID (`0=BOOM`..`4=LO-FI`) |
| | `create_loom3_acid` | Create a `LOOM3 ACID` instrument + GRID (optional starter riff) |
| | `generate_acid_line` | Generate a 16-step acid bassline in the active scale |
| | `set_instrument_synth` | Populate a 1-based slot from a Sound Lab preset |
| | `set_instrument_params` | Edit mix/envelope & Sound Lab synth/drum/FX knobs (auto re-renders) |
| | `set_loom3_params` | Tune LOOM3 waveform, cutoff, resonance, env mod, decay, accent & drive |
| | `set_sid_patch` | Create or edit a live ChipTune/SID patch on a 1-based slot |
| | `set_instrument_envelope` | Set `vol_env`/`pan_env` breakpoints, sustain/loop flags & vibrato |
| | `import_sample` | Import a WAV, MP3, or FLAC audio file into a 1-based slot (optional loop) |
| | `edit_sample` | DC remove, trim, reverse, fade in/out, normalize, loop points & `sample_map` |
| | `clone_pattern` | Duplicate a pattern into a new slot (optionally insert into orders) |
| | `transform_pattern` | Transpose (follows song scale `LOCK`; `channels` for block ranges), scale velocity, humanize, rotate, clear, Euclidean, or resize |
| | `set_groups` | Create/replace sidebar `channel_groups` and `instrument_groups` |
| | `apply_master_fx_preset` | List or apply built-in Master FX presets |
| | `set_mixer` | Set `global_volume`, `master_volume`, `swing`, `restart_pos`, limiter & channel vol/mute/solo (`--live`) |
| | `transport` | Live GUI `play_song`/`play_pattern`/`stop`/`pause`/`jump_order`/`switch_screen`/mute/solo |
| | `set_master_fx` | Configure Drive/Crush, Ping-Pong Delay, and Stereo Reverb |
| **Export / Undo** | `export_wav` | Render and save a 16-bit stereo WAV |
| | `export_stems` | Bounce individual active channel WAV stems |
| | `export_mod` | Export as a 4-channel ProTracker MOD |
| | `undo` / `redo` | Revert/re-apply edits (wired to real GUI undo/redo stack in `--live` mode) |

---

## 2. In-App AI Assist Panel (`AI` button / ++ctrl+shift+i++)

Click the cyan **`AI`** button in the top tabs bar (right after `VIS`) or press
++ctrl+shift+i++ to open the retro VGA **AI Assist** modal.

![AI Assist Chat panel](../assets/screenshots/ai-assist.png)

### `CHAT` tab
- Wrapped color-coded conversation log (`YOU>`, tool lines in cyan, `AI >`,
  `ERR>`).
- Quick starter prompt chips (`Acid 126 BPM`, `Analyze mix`, `Custom scale`).
- Prompt input bar (`Enter` sends) with **`SEND`**, **`UNDO`**, and **`CLR`**.
- **Live streaming & progress strip:** shows an animated spinner, elapsed
  timer, tool round (`R1/6`), current phase/tool call, live token count &
  **`tok/s`** (from SSE streaming chunks, `usage.completion_tokens`, or
  llama.cpp `timings.predicted_per_second`), streams partial replies directly
  into the log, and logs tool executions with durations as they complete.
- Runs the OpenAI-compatible tool loop (up to **6 tool rounds** per prompt) on
  a background thread against a snapshot of the song and commits edits back as
  a **single undo step** (`"AI Assist"`).
- Top-right badge displays `MCP LIVE :<port>` when the live bridge is active.

### `SETTINGS` tab
- One OpenAI-compatible client (`BASE URL`, `MODEL`, masked `API KEY`) works
  with **Ollama**, **llama.cpp**, **LM Studio**, **OpenAI**, **OpenRouter**,
  and compatible endpoints.
- One-click preset buttons: **`Ollama`**, **`llama.cpp`**, **`LM Studio`**,
  **`OpenAI`**.
- **`SCAN LOCAL AI`** probes local servers on a background thread and lists
  running models to select in one click:
  - Ollama: `http://127.0.0.1:11434/api/tags`
  - llama.cpp: `http://127.0.0.1:8080/v1/models`
  - LM Studio: `http://127.0.0.1:1234/v1/models`

![AI Assist Settings panel](../assets/screenshots/ai-settings.png)

!!! tip "API key security"
    Keys are stored in your OS config directory as **`ai_config`**, created
    owner-only (`0600` on Unix) before any bytes are written — **never** inside
    `.loomtrak` project files and **never** on a command line: the
    `Authorization` header is handed to `curl` over stdin (`-K -`), so it does
    not show up in `ps` or `/proc/<pid>/cmdline`. Remote endpoints must use
    **`https://`** when a key is set (plain `http://` is only allowed for local
    loopback servers without a key). You can also leave the key field empty
    and set `LOOMTRAK_AI_API_KEY` or `OPENAI_API_KEY` in your environment.

---

## 3. Startup Welcome Dialog

On normal interactive launch (no song path on the CLI and not `--screenshot`),
LoomTrak opens the **Welcome** dialog (also reopenable anytime by clicking the
**`LoomTrak`** logo in the top-left corner):

- **Logo & version banner** with live update status strip.
- **Inline crash recovery:** if an orphaned autosave is found, **`RECOVER`** /
  **`DISCARD`** appears directly inside Welcome instead of stacking two popups.
- **Recent projects** (up to 5, persisted in `settings`) and **`OPEN FILE...`**.
- **Demos:** quick launch for `Midnight Acid`, `Neon Circuit`, and `Firebreather`.
- **4 starter templates:**
  - `Empty (4 ch)` — blank classic tracker module
  - `Acid / Techno` — 126 BPM, C Minor locked, `BOOM` kit + `LOOM3 ACID`
  - `Chiptune / SID` — 150 BPM, 4ch chip/SID voices
  - `Beat + Synth` — 120 BPM, `BOOM` kit + `Saw Bass`, `Pulse Lead`, `Warm Pad`
- Persisted **`[x] Show on startup`** and **`[x] Check updates`** toggles.

![Startup Welcome dialog](../assets/screenshots/welcome.png)

---

## 4. Update Checker & Installer

LoomTrak checks for new releases safely without relying on GitHub's 60/hr/IP
REST API quota:

1. **Static CDN manifest:** fetches
   `https://github.com/franticnick/loomtrak/releases/latest/download/latest.json`
   (generated automatically inside every GitHub release alongside
   `SHA256SUMS.txt`), falling back to `api.github.com` only for older releases.
2. **24-hour cooldown cache:** stores `last_update_check` and `last_update_tag`
   in `settings` so automatic startup checks run at most once per day (offline
   errors also back off for 24h). Clicking **`CHECK UPDATES`** always bypasses
   the cache.
3. **SHA-256 verification:** clicking **`UPDATE & INST`** downloads the
   platform-matched package to `Downloads/` (or temp fallback) and verifies it
   against `SHA256SUMS.txt` using a built-in pure-Rust SHA-256 implementation.
4. **Platform-appropriate install:**
   - **Linux `.deb`:** launches **`gdebi-gtk`** directly (Linux Mint's Package
     Installer), falling back to **`xdg-open`**, and only showing the manual
     `sudo dpkg -i` command if no GUI handler is available.
   - **Linux `.AppImage`:** marks executable, atomically replaces `$APPIMAGE`,
     and prompts to restart.
   - **Windows `.exe`:** launches the downloaded setup installer.
   - **macOS `.dmg`:** opens the disk image to drag `LoomTrak.app` to Applications.

No background `sudo` commands are ever executed, and automatic checks can be
turned off anytime via **`[ ] Check updates`**.
