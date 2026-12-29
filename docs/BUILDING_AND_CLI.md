---
title: Building, CLI & Publishing
description: Build LoomTrak from source, use every GUI and CLI option, run tests, and build the documentation site.
---

# Building, CLI & Publishing

This page covers installing LoomTrak, building from source, every command-line
option, headless screenshots, testing and building this documentation site.

---

## Quick start

### Requirements

- **Rust 1.85 or newer** (edition 2021, MSRV 1.85). Install via
  [rustup](https://rustup.rs/).
- **Linux build tools and ALSA headers** (for audio output and input), plus `pkg-config`:

    === "Debian / Ubuntu"
        ```bash
        sudo apt-get install -y build-essential pkg-config libasound2-dev
        ```

    === "Fedora"
        ```bash
        sudo dnf install -y gcc pkgconf-pkg-config alsa-lib-devel
        ```

    === "Arch Linux"
        ```bash
        sudo pacman -S --needed base-devel pkgconf alsa-lib
        ```

- A working **X11 or Wayland** desktop session for the window. `minifb` loads
  X11/Wayland client libraries dynamically at runtime.
- **macOS and Windows** are supported by the upstream `cpal`/`minifb` crates,
  but LoomTrak is currently built and tested primarily on Linux.

### Prebuilt packages

Download the latest release from
**[GitHub Releases](https://github.com/franticnick/loomtrak/releases)**:

| Platform | Packages |
|---|---|
| Linux x64 | `.deb`, `AppImage`, portable `.tar.gz` |
| Linux ARM64 / Raspberry Pi | `.deb`, portable `.tar.gz` (`linux-aarch64`; 64-bit Raspberry Pi OS, Pi 4/5 recommended) |
| Arch Linux x64 | `.pkg.tar.zst` (`sudo pacman -U ...`) |
| macOS | universal `.dmg` / app `.zip` (Intel + Apple Silicon) |
| Windows x64 | Inno Setup installer `.exe`, portable `.zip` |

### Build from source

```bash
git clone https://github.com/franticnick/loomtrak.git
cd loomtrak
cargo build --release
./target/release/loomtrak
```

On Windows the binary is `target\release\loomtrak.exe`. Open a module directly:

```bash
./target/release/loomtrak song.xm
./target/release/loomtrak song.mod
./target/release/loomtrak project.loomtrak
```

Release builds use thin LTO, one codegen unit, symbol stripping and
`panic = "abort"` (see `Cargo.toml`).

The app opens with the built-in procedurally synthesized demo **“Neon
Circuit”**, stopped and ready to play. If no audio output device is available,
playback, VU meters and scopes continue in a silent clock-driven mode.

!!! tip "First launch"
    Press **`F5`** to play, **`Ctrl+T`** for the interactive tour, and **`F1`**
    (or **`?`** in any dialog) for contextual visual help. See the
    [User Guide](USER_GUIDE.md) for the full workflow.

---

## GUI options

```text
loomtrak [OPTIONS] [FILE.xm|FILE.mod|FILE.s3m|FILE.it|FILE.sid|FILE.loomtrak]
```

| Option | Description |
|---|---|
| `--screenshot FILE.ppm` | Render the initial screen (or open dialog) to a binary PPM and exit; needs no display |
| `--screen NAME` | Initial editor screen: `pattern`, `instrument`, `sample`, `orders`, `arranger`, `grid`, `jam`, `help`, `tutorial`, `vis` |
| `--dialog NAME` | Open a dialog immediately (useful with `--screenshot`): `open`, `save`, `project`, `export`, `import`, `message`, `confirm`, `prompt`, `fxassist`, `tools`, `soundlab`, `lanepicker`, `info`, `songlist`, `audio` (alias `monitor`), `audiodevices`, `record`, `render`, `slice`, `sidkit` (alias `sid-kit`), `midi`, `analysis`, `masterfx`, `route` (aliases `buses`, `automation`, `macros`), `notes`, `help`, `welcome`, `ai`, `aisettings` |
| `--theme NAME` | Built-in palette preset for this launch: `classic-vga`, `green-phosphor`, `amber-phosphor`, `cobalt`, `royal-blue`, `graphite-orange`, `steel-teal`, `lagoon`, `high-contrast`. Interactive theme changes are saved to a per-user config file and restored on the next GUI launch; headless screenshots ignore the saved value unless `--theme` is passed. |
| `--mute-audio` | Do not open an audio device (testing/headless) |
| `--no-midi` | Do not connect MIDI input ports |
| `--scale 1\|2` | Initial window scale: `1` = 960×540, `2` = 1920×1080 (default 2; default **1 on Linux ARM64**); the window is freely resizable with aspect-fit scaling |
| `--integer-scale` | Snap framebuffer scaling to whole integers with themed letterboxing borders (toggle anytime with `Ctrl+Shift+L`) |
| `--reduced-motion` | Disable title marquee and smooth decorative motion |
| `--help`, `-h` | Print CLI help (depending on argument position; see `loomtrak --help`) |

Examples:

```bash
# Render the Pattern contextual help screen headlessly
./target/release/loomtrak --screenshot pattern-help.ppm --screen pattern --dialog help

# Render the Pattern screen headlessly
./target/release/loomtrak --screenshot pattern.ppm --screen pattern --mute-audio --no-midi
```

The window is a 960×540 logical 16:9 canvas that scales with aspect-fit
letterboxing to any window size. Every scrollbar supports click-to-jump, thumb
dragging and mouse wheel; the right sidebar keeps the Instruments list, AUDIO
strip, Mixer and Inspector visible on every screen.

---

## CLI commands

```text
loomtrak [OPTIONS] [FILE.xm|FILE.mod|FILE.s3m|FILE.it|FILE.sid|FILE.loomtrak]   Open GUI
loomtrak render <FILE> [-o OUT.wav] [--rate HZ] [--duration SECS]
loomtrak info <FILE>                                  Print module metadata (+ S3M/IT/SID import notes)
loomtrak export-mod <FILE> [-o OUT.mod]               Export 4-channel MOD
loomtrak demo [OUT.xm]                                Write built-in demo XM
loomtrak samplepack [DIR]                             Export Starter Kit WAVs + starter.xm
loomtrak mcp [--live | --file PATH | --new]           Run stdio MCP server (live GUI or headless)
loomtrak help | --help                                Show help
loomtrak version | --version                          Show version
```

### `loomtrak render`

Render a module/project to a **16-bit stereo WAV** using the offline engine.

| Option | Default | Notes |
|---|---|---|
| `-o`, `--output OUT.wav` | input path with `.wav` extension | Output WAV path |
| `--rate HZ` | `44100` | 8000–192000 Hz |
| `--duration`, `--seconds SECS` | `600.0` | 0.1–7200 seconds; safety cap for looping songs |

- Plays from order 0 row 0 through the song; stops when playback would leave
  the last order, or at `--duration` for looping songs (`Bxx` jumps).
- The last 5 ms are faded to avoid end clicks.
- Streams 16-bit PCM directly to disk via `WavStreamWriter` (computing peak and
  RMS on the fly instead of buffering the whole song in RAM).
- Prints rendered duration, frame count, peak and RMS.
- CLI rendering uses the module data and the mixer/limiter state stored on the
  song (`.loomtrak` `MIXS`; default unity/unmuted/limiter-on for XM/MOD/older
  projects). GUI `F11` export captures your live master/channel/mute/solo and
  limiter mix instead.

```bash
./target/release/loomtrak render assets/demo.xm -o demo.wav --rate 48000 --duration 60
```

### `loomtrak info`

Prints name, tracker/author, channels, orders/restart, patterns (first 8 with
rows/event counts), speed/BPM, arranger overrides, frequency engine, estimated
duration, order list and up to 16 non-empty instruments with sample details and
envelope summaries.

```bash
./target/release/loomtrak info assets/demo.xm
```

### `loomtrak export-mod`

Export a module as a **4-channel ProTracker MOD** (`-o` / `--output`, default
input path with `.mod`). Arranger lanes are flattened first; samples convert to
8-bit; octave folding, 64-row/pattern limits and unsupported-effect warnings are
printed. The output is validated by the test suite and decodes in libopenmpt.

```bash
./target/release/loomtrak export-mod song.xm -o song.mod
```

### `loomtrak demo`

Write the built-in **Neon Circuit** demo as an XM file (default `demo.xm`).

```bash
./target/release/loomtrak demo demo.xm
```

### `loomtrak samplepack`

Write the 28-instrument **Starter Kit** to a directory (default
`starter-kit/`): 28 16-bit 8363 Hz WAV files (`01_kick_tight.wav`,
`02_kick_deep.wav`, …) plus `starter.xm` with the kit loaded into instruments
01–28 and an empty pattern. WAV channel layout follows each sample's PCM:
mono samples are written as mono WAVs and interleaved stereo samples as stereo
WAVs (the current Starter Kit sounds are all mono).

```bash
./target/release/loomtrak samplepack my-pack
```

### `loomtrak help` / `version`

Print the built-in usage text or version string. Shell examples in these docs
assume the binary is on `PATH` or called as `./target/release/loomtrak`.

---

## Audio, MIDI and platform notes

- **Audio backend:** CPAL opens an output stream; on Linux this uses ALSA
  (PipeWire systems normally provide the ALSA compatibility layer). LoomTrak
  requests a 1024-frame fixed buffer (~23 ms at 44.1 kHz, or four 256-frame
  ALSA periods) with a 512-frame buffer and then the device default as
  fallbacks. This keeps keyboard preview responsive while giving the audio
  callback enough slack to avoid underrun clicks under CPU load. If no audio
  device is available it runs in silent clock mode.
- **Audio input (Record):** the Sample editor **Record** dialog opens a second
  CPAL stream on the chosen input device (ALSA on Linux, CoreAudio on macOS,
  WASAPI on Windows), taking the first two channels as stereo when the device
  exposes 2+ channels and otherwise mono. The stream runs only while the record
  dialog is open; no input device or a permission failure is reported inside
  the dialog instead of failing silently. Headless `--screenshot`/test sessions
  do not open hardware (the dialog reports that capture needs a live audio
  session). Render-to-sample is fully offline and needs no input device.
- **MIDI input:** all MIDI input ports are opened at startup unless
  `--no-midi` is passed; Launchkey ports are configured automatically.
  Top-bar **`RESCAN`** / `Ctrl+Shift+R` closes and reopens MIDI ports for
  devices plugged in after launch. See [MIDI & Launchkey](MIDI_AND_LAUNCHKEY.md).
- **Raspberry Pi / ARM64 Linux:** build and run on 64-bit Raspberry Pi OS (Pi
  4/5 recommended) with the same prerequisites; use `rustup` for Rust 1.85+.
  Release builds include `loomtrak_*_arm64.deb` and
  `LoomTrak-*-linux-aarch64.tar.gz`; the GUI defaults to `--scale 1` (960×540)
  on ARM64, pass `--scale 2` for FullHD.
- **File formats:** XM 1.04 load/save, ProTracker MOD load and 4-channel export,
  S3M/IT conversion, C64 PSID (SID) import via the built-in 6502 player,
  native `.loomtrak` v2 projects (length-prefixed chunks, `SIDR` presence
  bitmask, atomic writes), WAV/MP3/FLAC audio import
  and streaming WAV render. Details and limits are in the [Reference](REFERENCE.md).

---

## Testing

```bash
cargo test --locked      # 594 tests: 366 library unit + 228 UI integration
cargo test --release
cargo build --release
```

CI runs `cargo test --locked` on Linux, macOS and Windows on every push and
pull request to `main` (`.github/workflows/ci.yml`).

The suite covers XM/MOD/WAV parsers and round-trips, WAV/MP3/FLAC audio decode and drop/import-browser flows (multi-select/grouped imports, multi-file drop grouped/separately prompt), S3M/IT/SID import (synthetic S3M/IT plus PSID player capture and export;
modules, IT2.14/2.15 decompression and corrupt-file robustness), pattern
machinery (loops/delays/breaks/jumps), envelopes and volume/panning behavior, ping-pong
playback, pattern editing/block operations, Pattern cell click audition with full FX/envelope processing and stopped/paused gating, and the Pattern chord-type drop-up menu, playback follow, dual-engine
toggle, FX Assist mapping and UI flow (including GRID context and
non-destructive draft preview), instrument/sample editing, Live Jam,
Arranger lanes and `.loomtrak` projects, pause/resume, Song Info, guided
tutorial, contextual help topics/maps/dialog `?`/navigation, clickable map/legend detail pages, keyboard drill-down/back, clicked-tab F1 targeting and dialog TAB HELP origin switching, visualizer FFT/
scopes/spectrum, folder prev/next navigation and song list picker, S3M/IT/SID
import notes dialog and SID import browser, colour theme presets/cycle/top-bar dropdown/palette remap,
channel and instrument groups (create/collapse/rename/remove/undo, project persistence),
GRID non-destructive multi-instrument setup/target-channel attach/step/page/column extend-detach/instrument-picker editing, active-grid preview, sound palette popup/hover preview/multi-instrument painting/drag-stroke undo, note/scale picker with scale snapping/OFF/scale persistence and scale dropdowns, FX badges/FX Assist Apply Next/FX transforms, non-destructive FX preview AUTO/TEST/Space, double-click clear, column-edit state reset, velocity levels/note entry/root-note latch, generator dialog, rhythm transforms, beat Shift-drag selection/copy-cut-paste/click-to-paste/page clipping, sidebar instrument +/- add/remove, instrument list Shift-range/Ctrl-cherry-pick multi-select and Del multi-delete, and default procedural drum kits,
golden-pixel and deterministic-audio regression smoke checks, interactive
scrollbars, mixer volume/master scaling and fader drag/reset, Launchkey
mapping/LED feedback, background WAV export progress/cancel, aspect-fit mouse
mapping, single-pattern WAV export, channel routing/send buses/ducking/automation/macros/MIDI learn (`MIXR` project round-trip), per-song mixer/limiter persistence (`MIXS` project round-trip and reset on module switch), sample-map paint/MAP ALL, sample auto-trim and transient slicing, offline render-to-sample bounces (pattern/channel/song, mixer/pan/width isolation, normalize), preview playhead LMB scrub and Space play/pause, input capture conversion/metering helpers and record/render dialog flows, instrument/sample
workflow actions, MIDI rescan request/state reset, transparent lookahead
limiter ceiling/waveform preservation, audio monitor DSP load/peak/counters and limiter settings, alternating channel-lane backgrounds and beat/bar row bands, all eight demo lanes populated, soft full-width pattern play-row tint,
centered continuous follow rotation/neighbouring-pattern context/row progress, every screen/dialog render, and embedded application icon decoding.

Compatibility cross-checks performed during development (libopenmpt/ffmpeg
decode checks, ProTracker MOD comparisons against libxmp test modules, live X11
GUI verification) are documented in
[Reference → Testing and verification](REFERENCE.md#testing-and-verification).

---

## Documentation site

This site is built with [MkDocs](https://www.mkdocs.org/) and
[Material for MkDocs](https://squidfunk.github.io/mkdocs-material/), and is
deployed to GitHub Pages by `.github/workflows/docs.yml` on pushes to `main`
and manual dispatches.

### Build or preview locally

```bash
python3 -m venv .venv-docs
.venv-docs/bin/pip install -r docs/requirements.txt
.venv-docs/bin/mkdocs serve        # live preview at http://127.0.0.1:8000
.venv-docs/bin/mkdocs build --strict
```

The site source lives in `docs/`; configuration is `mkdocs.yml`.
`tools/mkdocs_hooks.py` copies the repository `assets/` tree (screenshots,
icons) into the built site after MkDocs finishes, so Markdown image links like
`../assets/screenshots/pattern.png` work on both GitHub and the published site.

### Refreshing documentation screenshots

The images in `assets/screenshots/` are 960×540 palette PNGs rendered from the
current release. Most screens have a direct headless command:

```bash
BIN=./target/release/loomtrak
OUT=/tmp/loomshots && mkdir -p "$OUT"
$BIN --screenshot "$OUT/pattern.ppm" --screen pattern
$BIN --screenshot "$OUT/instrument.ppm" --screen instrument
$BIN --screenshot "$OUT/sample.ppm" --screen sample
$BIN --screenshot "$OUT/orders.ppm" --screen orders
$BIN --screenshot "$OUT/arranger.ppm" --screen arranger
$BIN --screenshot "$OUT/jam.ppm" --screen jam
$BIN --screenshot "$OUT/grid-setup.ppm" --screen grid
$BIN --screenshot "$OUT/help.ppm" --screen help
$BIN --screenshot "$OUT/tutorial.ppm" --screen tutorial
$BIN --screenshot "$OUT/visualizer.ppm" --screen vis
$BIN --screenshot "$OUT/fx-assist.ppm" --dialog fxassist
$BIN --screenshot "$OUT/soundlab.ppm" --dialog soundlab
$BIN --screenshot "$OUT/lane-picker.ppm" --dialog lanepicker
$BIN --screenshot "$OUT/context-help.ppm" --screen pattern --dialog help
$BIN --screenshot "$OUT/song-info.ppm" --dialog info
$BIN --screenshot "$OUT/welcome.ppm" --dialog welcome
$BIN --screenshot "$OUT/ai-assist.ppm" --dialog ai
$BIN --screenshot "$OUT/ai-settings.ppm" --dialog aisettings
$BIN --screenshot "$OUT/audio-monitor.ppm" --dialog monitor
$BIN --screenshot "$OUT/midi-export.ppm" --dialog midi
$BIN --screenshot "$OUT/mix-analysis.ppm" --dialog analysis
$BIN --screenshot "$OUT/master-fx.ppm" --dialog masterfx
$BIN --screenshot "$OUT/routing.ppm" --dialog route demos/firebreather.loomtrak
$BIN --screenshot "$OUT/dialog-open.ppm" --dialog open
$BIN --screenshot "$OUT/dialog-save.ppm" --dialog save
# With two or more modules in the folder and one loaded:
$BIN --screenshot "$OUT/song-list.ppm" --dialog songlist demos/midnight_acid.loomtrak
# With a converted S3M/IT/SID module that recorded conversion notes:
$BIN --screenshot "$OUT/import-notes.ppm" --dialog notes song.s3m
# Convert to 960x540 palette PNGs:
for f in "$OUT"/*.ppm; do convert "$f" -colors 256 -strip "PNG8:$OUT/$(basename "${f%.ppm}").png"; done
```

Theme previews can be rendered with `--theme NAME --screen pattern` (for
example `./target/release/loomtrak --theme amber-phosphor --screenshot
amber.ppm --screen pattern`). `assets/screenshots/themes.png` is a 3×3
contact sheet of all nine presets in `--theme` order.

Live and custom states (`playing.png`, `wav-export.png`, `groups.png`,
`grid-editor.png`, `loom3-acid.png`, `grid-step-multipage.png`, `add-instrument.png`,
`pattern-grid-badges.png`, `import-notes.png`, `routing.png`, and populated
`dialog-open.png` / `dialog-save.png` / `song-list.png` fixtures) are captured
with the app in the matching state (for example by driving `App`/`Engine` in a
small temporary helper, or from a live window). Re-render affected images whenever UI layout, hints or dialogs change,
and keep the PNGs in `assets/screenshots/` in sync with the docs and README.

### Publishing to GitHub Pages

1. In the GitHub repository open **Settings → Pages**.
2. Under **Build and deployment** choose **Source: GitHub Actions**.
3. Push to `main` (changing `docs/`, `mkdocs.yml`, `assets/` or the workflow)
   or run **Actions → Docs → Run workflow**.
4. The workflow builds with `mkdocs build --strict`, uploads the `site/`
   artifact and deploys it.

The expected public URL is **<https://franticnick.github.io/loomtrak/>**
(project Pages URL for `franticnick/loomtrak`).

---

## Release packaging

Pushing a version tag (`v*`) runs `.github/workflows/release.yml`, which builds
and publishes:

- Linux x64 `.deb`, `AppImage` and portable `.tar.gz`
- Linux ARM64 / Raspberry Pi `.deb` and portable `.tar.gz` (built on an ARM64 runner)
- Arch Linux `.pkg.tar.zst`
- macOS universal `.dmg` and app `.zip`
- Windows Inno Setup installer and portable `.zip`

The same workflow runs `cargo test --locked` before packaging. Local packaging
sources live under `packaging/` (`arch/PKGBUILD`, `windows/loomtrak.iss`,
`linux/` Debian assets).

---

See also: [Project & License](PROJECT_AND_LICENSE.md) ·
[Reference](REFERENCE.md) · [Back to docs home](index.md)
