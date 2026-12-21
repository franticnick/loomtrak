# LoomTrak {{TAG}}

**LoomTrak {{TAG}}** — a dual-engine retro tracker for FastTracker II XM
and ProTracker MOD modules, written in Rust.

## Downloads

- **Linux (.deb, Debian/Ubuntu x86_64):** install with
  `sudo apt install ./loomtrak_*_amd64.deb` (requires `libasound2`).
- **Linux (AppImage, x86_64):** `chmod +x LoomTrak-*.AppImage && ./LoomTrak-*.AppImage`.
- **Linux (portable .tar.gz):** extract and run `./loomtrak`.
- **Linux ARM64 / Raspberry Pi (64-bit Raspberry Pi OS / Debian arm64):** install with
  `sudo apt install ./loomtrak_*_arm64.deb`, or extract the `linux-aarch64` tar.gz
  (Pi 4/5 recommended; the window defaults to 960×540 on ARM64 — pass `--scale 2` for FullHD).
- **Arch Linux (x86_64):** install with `sudo pacman -U ./loomtrak-*-x86_64.pkg.tar.zst`.
- **macOS (universal Intel + Apple Silicon):** open the `.dmg` and drag
  LoomTrak to Applications, or unzip the `.zip`. The app is ad-hoc signed
  but not notarized; on first launch use right-click → Open if Gatekeeper blocks it.
- **Windows (x64 installer):** run `LoomTrak-*-windows-x64-setup.exe`.
- **Windows (portable .zip):** extract and run `loomtrak.exe`.
- `SHA256SUMS.txt` contains checksums for every asset.

## What's new in {{TAG}}

{{CHANGELOG}}

## Highlights

- XM and ProTracker MOD playback with dual XM-linear / ProTracker-Amiga engines
- Resizable FullHD VGA UI with persistent sidebar and interactive scrollbars
- Pattern editor with blocks, transpose, interpolation and playback follow
- FX Assist effect picker/editor, instrument and sample editors
- Non-destructive Song Arranger / Pattern Matrix and native `.loomtrak` projects
- Live Jam clip launcher, pause/resume, Song Info, guided tutorial
- Visualizer: channel scopes, 40-band spectrum and stereo vectorscope
- Eight built-in colour themes (Classic VGA default, Green/Amber Phosphor, Cobalt, Royal Blue, Graphite Orange, Steel Teal, Lagoon)
- S3M and IT import (converted to the XM engine on load), with in-app conversion notes in Song Info
- Folder song browsing: Songs in Folder picker, `<` / `>` buttons, auto-play and marquee title
- Double-click an order while playing to jump (Song), loop its pattern (Pattern) or launch it (Jam)
- XM/MOD/WAV export (WAV export with background progress and cancel)

See `README.md`, `docs/USER_GUIDE.md`, and `docs/REFERENCE.md` for usage,
build instructions, third-party notices and Terms of Use. Linux packages
embed the desktop entry and hicolor icons; the Windows installer creates
Start Menu and optional desktop shortcuts.

**License:** MIT. **Terms:** provided "as is" without warranties; see
`TERMS_OF_USE.md` in the archive.
