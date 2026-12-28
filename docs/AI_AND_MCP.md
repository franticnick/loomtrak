# AI Assist, MCP Server, Welcome & Updates

LoomTrak includes a built-in **AI Assist** VGA panel, a **Model Context
Protocol (MCP)** server for external coding/music agents (headless **or** live
GUI), a **startup Welcome dialog** with templates, and a lightweight
**SHA-256-verified update checker**.

---

## 1. MCP Server (`loomtrak mcp`)

LoomTrak exposes **84 music-semantic tools** over standard JSON-RPC 2.0 MCP
(`stdio`), letting external agents (Antigravity, Claude Desktop, Cursor, Codex,
etc.) inspect songs, query scales/degrees/diatonic chords and write roman-numeral
progressions, compose with readable note names (`C-3`, `F#4`, `OFF`) or scale
degrees, generate deterministic seeded melodies/basslines/arpeggios/chords and
develop motifs, build mixed synth/drum/FX/SID/acid/audio layers, build
`GRID`/`LOOM3 ACID` riffs, dial in `Master FX`, run deterministic
mix/spectrum/timbre/masking/clipping/stem/arrangement analysis with audio-aware
feedback, apply groove/humanize/arrangement/batch transforms, generate MIDI
files, set up per-channel send buses/sidechain ducking/automation envelopes/macros, and export WAV/MOD/project files.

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
++ctrl+z++. Read-only tools and file exports never push undo or commit a module
snapshot. Live analysis, renders and exports use the GUI's current mixer
snapshot, pan/width/mute/solo state and limiter ceiling; headless sessions use
the song's stored mixer/limiter state (`.loomtrak` `MIXS`, neutral defaults for
other files). `set_mixer` updates that stored state in both live and headless
sessions.

Live tool calls run one at a time on a background worker thread, so heavy
offline analysis, renders and exports keep the tracker UI and audio thread
responsive; queued requests stay ordered. Live-only commands (`transport`,
`undo`, `redo`, `set_mixer`) still run directly on the UI thread. If the song is
edited in the UI while a mutating MCP tool is running, the tool returns a retry
error instead of overwriting the newer edit. Bridge calls wait up to 180 seconds
for a tool result, and idle client connections stay open.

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

### Available MCP tools (84)

| Category | Tool | Purpose |
|---|---|---|
| **Inspect & workflow** | `get_agent_guide` | Iterative-composition workflow: stages, tool sets, rules, mix targets, **composition playbook** (scale/chord tables, register separation, motif development, call-and-response, common progressions, genre sound-design pairings), current song state and suggested next steps |
| | `get_scale` (alias `describe_scale`) | Scale reference: root/scale, semitone intervals, degrees with note names/octaves, two-octave note list, diatonic triads and seventh chords (roman/quality/intervals/notes), common progressions and degrees; optional `key`/`scale`/`octave` |
| | `get_song_summary` | BPM, speed, channels, scale, patterns, orders, grids, FX state |
| | `get_mixer_state` | Master volume, limiter state/ceiling and per-channel volume/pan/width/mute/solo (stored song mixer; live values in `--live`) |
| | `list_scales` | All 16 built-in scales plus custom scales in this song |
| | `list_instruments` | Instrument slots (1-based decimal + `slot_hex` UI label like `0D`), names, layer count, stereo flag, frames, SID/acid flags |
| | `get_instrument` | Slot mix, envelopes, LOOM3/Sound Lab/SID knobs and per-layer sample details (channels, frames, peaks, loops, model and full generator `params` object); slots are 1-based decimal (`0D` hex = slot 13; hex strings like `"0D"` accepted) |
| | `list_presets` | Search Sound Lab/SID/LOOM3 presets with `role`, `tags`, `looped`, `needs_off`, `register`, `character`, `description`; filter by `query`/`role`/`model`/`looped`/`needs_off` |
| | `list_effects` | All tracker FX codes (`0..Z`, `E1..EE`, `X1/X2`, `Y/Z` LOOM3) |
| | `get_pattern` | Non-empty cells with readable note names (`C-4`, `OFF`, etc.) and both decimal `ins` and UI hex `ins_hex` |
| | `get_grid` | GRID inspector: voice/instrument/channel mapping per column (decimal `instrument` + UI `instrument_hex`), per-page 16-step hit strings, lit step details, or LOOM3 acid gate/accent/slide/lock steps |
| | `get_matrix_orders` | Song order slots and per-channel `*Pxx` / `OFF` overrides |
| | `get_master_fx` | All Master FX bus parameters |
| | `get_routing` | Per-channel sends/filter/ducking, send bus params, automation lanes, macros and MIDI mappings |
| **Analysis** | `analyze_audio` | Original 6-band offline summary (peak/RMS/crest, DC, clips, stereo, centroid, per-channel levels) |
| | `analyze_mix` | Master mix: true peak, RMS, crest, K-weighted LUFS (integrated/momentary/short-term), DC, stereo, 10-band spectrum, clipping/limiter report, active channels and deterministic feedback |
| | `analyze_spectrum` | 10 mix bands + 30 third-octave bands (Hz/dB/%), top 5 peaks, centroid, 85% rolloff, spectral flatness |
| | `analyze_masking` | Per-channel isolated pre-master spectra + pairwise overlap/conflict/level-gap masking pairs and feedback |
| | `analyze_clipping` | Heard output clip samples/events + limiter hits, plus limiter-bypass pass with hard-clip frames and clip events |
| | `compare_stems` | Master vs sum of per-channel pre-master stems vs direct pre-master render: LUFS/peak/band deltas, linearity check, stem shares |
| | `analyze_arrangement` | Per-order pattern/rows/timing/energy/LUFS/notes/active channels, channel coverage, unused patterns, dynamic arc and feedback |
| | `analyze_composition` (alias `critique_song`) | Symbolic song critique (no render): 0..100 scorecard + per-channel/pattern/slot metrics, `melody` entries (per pitched pattern/channel: contour, interval stats, scale fit, repetition, phrase lengths, rhythmic density, tension/resolution, suggested edits) and prioritized issues with locations/suggestions/suggested_tool for scale fit, looped-note bleed, missing instruments, register overlap, dense parts, semitone clashes, melodic repetition/leaps, arrangement contrast, flat dynamics |
| | `critique_melody` | Read-only melodic critique for one channel/pattern (auto-picks busiest): contour, interval stats/leaps, scale fit/out-of-scale, repetition/motif repeats, phrase lengths, rhythmic density, syncopation, tension/resolution against other channels and concrete suggested edits |
| | `analyze_timbre` (alias `analyze_instrument`) | Isolated sound-design analysis: renders a note (`slot`+`note`, optional `hold_ms`) or pattern channel (`mode:"pattern"`) and reports attack/decay/sustain envelope, peak/RMS/crest, spectral centroid/rolloff/flatness, 10-band energy, stereo width/correlation, harmonic/noise ratio and overall character |
| **Song & Scale** | `new_song` | Create a fresh module (`channels`, `name`, `bpm`, `speed`) |
| | `set_grid_scale` | Set a GRID's root/key and scale like the GRID note picker; `song_wide:true` applies the song scale and syncs all GRIDs; one undo step or `dry_run` |
| | `create_starter` | Replace the song with a musical starter template (styles: `techno`, `house`, `acid`, `synthwave`, `chiptune`, `dnb`, `hiphop`, `electro`): drum-kit GRID + groove/fill, bass, 3-channel chord pad, lead/arp, progression, mix & sends, 2 patterns and orders `[0,0,1,0]`; returns full layout/mapping |
| | `load_song` | Load `.loomtrak`, `.xm`, `.mod`, `.s3m`, `.it`, or `.sid` |
| | `save_song` | Save lossless `.loomtrak` or `.xm` |
| | `set_song_meta` | Update title, BPM, speed, channels, linear flag, scale/root/lock |
| | `add_custom_scale` | Create (and optionally apply/lock) a custom scale |
| **Compose** | `create_pattern` | Add an empty pattern and optionally append to orders |
| | `set_pattern_notes` | Atomic validated note/FX writer (legacy name; same engine as `write_track`, `auto_off` defaults false). Rejects invalid events with reasons without partial mutation; `vol` is tracker volume 0..64 |
| | `write_track` | Preferred high-level writer: bar/beat/step or row positions (16 rows/bar, 4 rows/beat), notes/chords via `note`/`notes[]` OR `degree` (+`octave`, e.g. `5`, `"b3"`) OR `roman`/`chord` (`"i"`, `"V7"`, `"ivsus4"`, optional `voicing`/`inversion`/`octave`), `length`/`length_beats` emitting OFF, `auto_off` closing looped/SID notes at pattern end, `snap_to_scale`/`quantize_to_scale`/`snap_notes_to_scale`, `key`/`scale` overrides, `dry_run`, structured `applied`/`rejected`/`warnings`/`snapped_notes`. An ins-only event (`{"row":0,"ch":0,"ins":14}`) retargets an existing cell's instrument while preserving note/velocity/FX; `ins` accepts decimal slots or UI hex strings like `"0D"` |
| | `write_progression` | Write roman/degree chords across consecutive channels from a progression array/string/objects (`i VI III VII`, `I IV V I`, `[1,4,5,1]`, `V7`, `sus4`, `-` rests) with voicing (`triad`/`7th`/`sus`/`add9`/`9th`), inversions, `voice_leading`, register limits (`range_low`/`range_high`), held bars/beats/rows and automatic bass roots (`bass_channel`, `bass_octave`, `auto_bass`); one undo step or `dry_run` |
| | `generate_melody` | Deterministic seeded melody generator: key/scale, bars/rows, `grid_rows`, `density`, `syncopation`, `rests`, register, contour (`arch`/`ascending`/`descending`/`wave`/`flat`/`random`), explicit motif, `max_leap`, phrase bars, repetition/variation (`repeat`/`sequence`/`inversion`/`call-response`/`mixed`), gate/OFFs and `humanize` (velocity/timing/pan); one undo step or `dry_run` |
| | `generate_bassline` | Deterministic seeded bassline over roots/progression: grooves (`straight`/`driving`/`syncopated`/`funk`/`acid`/`walking`/`sixteenths`) or custom 16-step rhythm (`x/X/o/f/p/s/~`), octave/register, `passing_tones`, `slides` (tone-porta 3xx), accent/slide hints; one undo step or `dry_run` |
| | `generate_arp` | Deterministic seeded arpeggiator: chord progression or scale mode, rate (`1/16`..`bar` or `step_rows`), direction (`up`/`down`/`updown`/`downup`/`random`), `octave_span`, `gate`, register, rhythm mask and accents; one undo step or `dry_run` |
| | `generate_chords` | Generate pad/keys/comp/stab/pulse comping from a progression with voicing, inversion/voice-leading, range limits, rhythm mask/hit lengths and optional bass roots; one undo step or `dry_run` |
| | `develop_motif` | Develop an existing phrase on a channel: `sequence` (diatonic steps), `transpose`, `invert`, `retrograde`, `augment`/`diminish`, `ornament` (passing/neighbor/trill), single op or `ops` chain; write in place or to `target_pattern`/`target_channel`/`target_row`; one undo step or `dry_run` |
| | `clone_pattern` | Duplicate a pattern into a new slot (optionally insert into orders) |
| | `transform_pattern` | Transpose (follows LOCK; `channels` blocks; `snap_to_scale`/`quantize_to_scale` override), `transpose_diatonic` (scale steps), `invert` (diatonic around `axis`), `retrograde`, `arpeggiate` (arp `0xy` effect chord), `legato`, `off_cleanup`, `quantize_to_scale`, scale velocity, humanize (velocity + timing `EDx` + optional pan `8xx`), groove (swing/accent/ghost), rotate, clear, Euclidean, resize |
| | `batch_transform` | Apply one transform op across several/all patterns in a single undo step |
| | `create_grid_kit` | Attach a 10-voice drum kit GRID (`0=BOOM`, `1=PUNCH`, `2=LO-FI`, `3=ELECTRO`, `4=CRUNCH`); returns `voices` mapping (voice → instrument slot → channel → lane) |
| | `create_sid_kit` | Create a curated ChipTune/SID kit GRID (`CHIP CLASSIC`, `CHIP DANCE`, `CHIP MELODIC`, `C64 3-VOICE`): live Sound Lab SID instruments in a sidebar Instrument Group + GRID with per-column root notes and song-scale defaults; returns `columns` (preset, root_note, channel, slot) and `scale` |
| | `create_grid_from_sid_presets` | Create a custom live-SID kit GRID from 2–16 SID preset names (`presets`, optional `name`, `base_channel`): instruments in a Group + GRID with automatic root notes and scale defaults; one undo step |
| | `generate_drums` | Program a drum-kit GRID with style grooves (`basic`, `house`, `techno`, `acid`, `synthwave`, `dnb`, `hiphop`, `electro`), per-voice 16-char overrides, bars/start page, swing (EDx), last-bar fill, clear |
| | `create_loom3_acid` | Create a `LOOM3 ACID` instrument + GRID (optional starter riff) |
| | `generate_acid_line` | Generate a 16-step acid bassline in the active scale |
| | `replace_instrument` | Retarget existing notes from one instrument slot to another across the song, one pattern or one channel (decimal slots or UI hex like `"0D"`), preserving notes/velocity/FX; one undo step or `dry_run` |
| **Arrange & groups** | `arrange_song` | Build the order list from `[{pattern, repeats}]` sections (max 256 slots) |
| | `edit_arrangement` | `repeat`/`copy`/`move`/`remove`/`reverse` order slots while preserving arrangement lane overrides |
| | `set_matrix_slot` | Update primary pattern and lane overrides (auto-extends up to 256 slots) |
| | `set_matrix_orders` | Replace the full Arranger/order sequence in one call |
| | `delete_matrix_slot` | Delete an Arranger/order slot and shift lane overrides |
| | `set_groups` | Create/replace sidebar `channel_groups` and `instrument_groups` (incl. `collapsed`) |
| **Instruments & samples** | `set_instrument_synth` | Populate a 1-based slot from a Sound Lab preset |
| | `set_instrument_params` | Edit instrument mix/envelope settings and ANY layer's full Sound Lab parameters (flat keys or nested `params`/`synth`/`drum`/`fx`/`sid`/`acid` objects), apply `preset`, `value`/`layer_name`; `layer:<index>` selects the 0-based layer (auto re-renders) |
| | `add_layer` | Add a mixed layer (`synth`/`drum`/`fx`/`sid`/`acid`/`audio`) to an instrument without replacing existing layers (up to 16): preset + full Sound Lab params or audio `path` with loop metadata, optional insertion index; one undo step or `dry_run` |
| | `edit_layer` | Edit any 0-based layer: name/volume/panning/finetune/relative_note/loop fields, preset, full generator params, or convert its type (`type`, `preset`/`path`); one undo step or `dry_run` |
| | `set_layer_type` | Convert a layer's type (`synth`/`drum`/`fx`/`sid`/`acid`/`audio`) with optional preset/params/path while keeping layer metadata; one undo step or `dry_run` |
| | `remove_layer` | Remove one 0-based layer and remap `sample_map` (points to layer 0, higher indices decrement); one undo step or `dry_run` |
| | `apply_motion_recipe` | Higher-level motion recipes: `arpeggio` (`0xy` chord/intervals), `vibrato` (`4xy` speed/depth), `pitch_slide` (`1xx`/`2xx` or `style:"tone"` `3xx`), `filter_curve`/`pwm_curve` (song-row automation lane shapes `sine`/`triangle`/`saw_up`/`saw_down`/`square`/`steps`/`random`); one undo step or `dry_run` |
| | `set_instrument_envelope` | Set `vol_env`/`pan_env` breakpoints, sustain/loop flags & vibrato |
| | `set_loom3_params` | Tune LOOM3 waveform, tuning, cutoff, resonance, env mod, decay, accent, drive plus extended pre-drive, filter attack, amp decay/release, slide time, key tracking, accent decay, pulse width and sub level |
| | `set_sid_patch` | Edit a live ChipTune/SID patch: a legacy instrument patch, or a SID generator layer via `layer:<index>` (or the first SID layer when omitted); accepts full SID fields incl. `legato`/`ring_mod`/`sync`/`mod_pitch` |
| | `set_grid_column_instrument` | Change a GRID column's instrument (same as the GRID PICK button): updates the column mapping and remaps existing hits from the old default instrument on that channel; accepts decimal slots or UI hex like `"0D"`; one undo step or `dry_run` |
| | `import_sample` | Import WAV, MP3 or FLAC (stereo preserved) into a 1-based slot (optional loop) |
| | `edit_sample` | Auto-trim (`trim_silence`), crop, reverse, fade, normalize, loops & `sample_map`; stereo tools `swap_channels`, `ms_encode`, `ms_decode`, `stereo_width`, `stereo_to_mono` |
| | `slice_sample` | Slice a sample/region (mode `transient` / `grid` / `equal` / `manual`, continuous sensitivity 1.0–9.0/max slices/grid step/parts/markers, normalize/zero_snap/edge_fade) into a merged pitch-compensated instrument, `destination:"group"` (one instrument per slice in an Instrument Group) with optional `create_grid:true` to build a GRID + channels from the group, or `destination:"layers"` (replace the source layer with one layer per slice in the same instrument, mapped from C-4) |
| | `render_to_sample` | Bounce pattern / isolated channel / song offline into a stereo sample (new slot or layer) |
| | `remove_instruments` | Clear multiple instrument slots in one undo step (pattern notes stay) |
| **Mix & live** | `set_master_fx` | Configure Drive/Crush, Ping-Pong Delay and Stereo Reverb |
| | `apply_master_fx_preset` | List or apply built-in Master FX presets |
| | `set_routing` | Set per-channel `send_a`/`send_b`/`filter`/sidechain ducking, Delay/Reverb send bus parameters and macros (`target` strings like `mfx:11`, `send_a:0`, `return:1`) in one undo step |
| | `set_automation` | Create/replace/clear song-row automation lanes (`volume`/`pan`/`filter`/`pwm`) with `[[row,value],...]` breakpoints in one undo step |
| | `set_mixer` | Set stored `master_volume` (0–200), limiter (enabled/ceiling_db), `restart_pos` and channel volume (0–200)/pan/width/mute/solo in one undo step; `global_volume`/`swing` are `--live` performance controls |
| | `transport` | Live GUI `play_song`/`play_pattern`/`stop`/`pause`/`jump_order`/`switch_screen`/mute/solo |
| **Export & undo** | `export_wav` | Render and save a 16-bit stereo WAV (honors live mixer/limiter snapshot) |
| | `export_stems` | Bounce individual channel WAV stems (honors live mixer/limiter snapshot) |
| | `export_midi` | Standard MIDI File type 1 (96 PPQ): Song, Pattern or row/channel Selection scope, channel tracks, order markers, `EDx` delays, CC7/CC10, program change |
| | `export_mod` | Export as a 4-channel ProTracker MOD |
| | `undo` / `redo` | Revert/re-apply edits (wired to the real GUI undo/redo stack in `--live` mode) |

### Deterministic analysis & audio-aware feedback

All analysis tools render the song offline through the real engine with a fixed
rate (default 44.1 kHz), bounded window (`seconds`), optional `start_order`, and
the session's `MixSnapshot` + limiter state. They are read-only, never push
undo, and return identical JSON for identical inputs.

- **`analyze_mix`** reports peak/true-peak (4x Catmull-Rom), RMS, crest, DC,
  stereo correlation/width/balance, BS.1770-style K-weighted LUFS (400 ms
  blocks, 100 ms hop, -70 LUFS absolute + -10 LU relative gating, 3 s short-term
  max), 10 spectral bands, centroid, 85% rolloff and flatness, plus a
  `clipping` block (heard output + limiter-bypass pass with hard-clip frames)
  and `feedback`.
- **Feedback** is a deterministic rule list of `{code, severity, message,
  suggestion?, channels?}`. Codes include `silence`, `hard_clipping`,
  `output_clipping`, `limiter_activity`, `true_peak_hot`, `quiet_mix`,
  `loud_mix`, `dense_mix`, `dc_offset`, `narrow_stereo`, `phase_issue`,
  `bass_heavy`, `dull_highs`, `boxy_mids`, `mid_heavy`, `master_fx_bypassed`
  and `healthy_mix`.
- **`analyze_masking`** isolates each audible channel with Master FX and limiter
  off (pre-master, keeping fader/pan/width) and compares 30 third-octave band
  energies pairwise (`overlap_pct`, `conflict_pct`, `level_diff_db`,
  `shared_bands`, `severity`) and emits `masking_conflict` warnings.
- **`analyze_clipping`** reports clip events (`start_s`, `duration_ms`,
  `peak_db`, `channels`, `samples`) in the heard output and in a limiter-bypass
  pass, where `raw_over_frames` counts frames above 0 dBFS.
- **`compare_stems`** renders the master as heard, a direct pre-master render
  (Master FX + limiter off), and each channel stem pre-master; checks that the
  stems sum back to the direct pre-master (`matches`), measures the
  Master FX/limiter contribution (LUFS/peak/true-peak/band deltas) and reports
  each stem's energy share.
- **`analyze_arrangement`** lists each order slot's pattern, rows, nominal
  timing, measured energy/peak/LUFS (up to 120 s), cells/notes/active channels,
  channel coverage, unused patterns and structural feedback (empty/silent
  orders, level jumps, sparse channels, wide dynamic arc).

### Composition playbook (built into `get_agent_guide`)

`get_agent_guide` returns a `composition_playbook` with the same tables an
experienced arranger would keep on a desk, so agents can generate better
melodies quickly:

- **Scale and chord tables:** `get_scale {key, scale}` prints the exact notes,
  degrees, diatonic triads (`I ii iii IV V vi vii°` in major, `i ii° III iv v VI
  VII` in natural minor, modes and harmonic/melodic minor), diatonic sevenths
  (`Imaj7 ii7 iii7 IVmaj7 V7 vi7 viiø7`, etc.), voicings and common
  progressions as roman numerals and degree numbers. Roman case controls
  chord quality (`i` in C major borrows C minor; `V7` is dominant; suffixes
  include `7`, `maj7`, `sus2`, `sus4`, `add9`, `9`, `dim`).
- **Register separation:** sub bass `C-1..C-2`, bass `C-2..C-3`, low pad
  `C-3..C-4`, chords/keys `C-4..C-5`, lead `C-4..C-6` (often `C-5..C-6`),
  sparkle/FX `C-6..C-7`, drums kick `C-3..C-4`, snare `C-4..C-5`, hats
  `C-5..C-6`. Keep medians apart unless intentionally layering, and pan parts
  separately.
- **Motif development:** a 3–5 note, 1–2 bar motif with a clear rhythm cell;
  then `develop_motif` with `sequence` (1–3 diatonic steps), `invert`,
  `retrograde`, `augment`/`diminish` or `ornament` (`passing`/`neighbor`/
  `trill`), or `generate_melody` with `phrase_bars`, `repetition` and
  `variation:'mixed'`. Chain `ops` to build an A/B section.
- **Call-and-response:** lead asks a 2-bar question ending on a hanging tone
  (degree 2 or 5); the answer arrives after a rest (same or second channel),
  often inverted/retrograde or a register away, and resolves on degree 1 while
  bass/pad hold.
- **Common progressions:** pop `[I V vi IV] [I IV V I] [vi IV I V] [ii V I]`;
  minor `[i VI III VII] [i iv v i] [i VII VI VII] [i VI iv V]`; Dorian
  `[i IV i VII]`; Mixolydian `[I VII IV I]`; Phrygian `[i bII i bVII]`;
  Lydian `[I II I vi]`; harmonic minor `[i iv V i]`; neo-soul
  `[ii7 V7 Imaj7] [Imaj7 vi7 ii7 V7]`; blues `[I7 IV7 I7 V7]`.
- **Genre sound-design pairings:** techno (4-on-floor kick, offbeat hats,
  rolling/acid bass, minor pad `[i VI III VII]`, 124–134 BPM), house (clap
  2/4, offbeat open hat, octave bass, 7th stabs, 120–126), synthwave
  (detuned saw pad, 16th arp, gated snare, saw lead with vibrato, 85–110),
  chiptune/SID (pulse lead/arps with PWM, triangle/saw bass, noise drums, SID
  kits, 120–160), acid (LOOM3 saw/square 303 with cutoff/resonance automation,
  accents and slides, 125–140), hiphop (swung drums, sub bass slides, dusty
  min7/maj7 keys, sparse melody, 80–100), electro (syncopated kick, gliding
  808 bass, robotic arp, 125–135), drum & bass (two-step break, moving sub
  reece/pad, fast arp, 160–175) and ambient/downtempo (slow wide pads, sparse
  bell motif, soft sub, 70–100).

The deterministic generators (`write_progression`, `generate_melody`,
`generate_bassline`, `generate_arp`, `generate_chords`, `develop_motif`) use a
seeded PRNG, accept `dry_run`, validate before mutating and create at most one
undo step. `write_track` and `transform_pattern` add degree/roman input,
`quantize_to_scale`/`snap_notes_to_scale`, diatonic transpose, invert,
retrograde, arpeggiate, legato and OFF cleanup.

### Iterative composition workflow

Call `get_agent_guide` first for the live version of this checklist, current
song state and suggested next steps:

1. **Orient:** `get_agent_guide` → `get_song_summary` / `get_mixer_state` /
   `list_instruments` / `get_pattern` / `get_grid`; use `list_presets` with
   `role`/`needs_off` filters to pick sounds by role.
2. **Compose:** `get_scale` for notes/degrees/diatonic chords/progressions,
   `write_progression` for roman/degree chords with voice-leading and bass
   roots, `generate_melody` / `generate_bassline` / `generate_arp` /
   `generate_chords` (seeded, `dry_run`-capable) and `develop_motif` for phrases;
   or `create_starter` (fast high-quality template with full layout/mapping) /
   `create_pattern` + `write_track` (bar/beat addressing, `degree`/`roman`
   input, chords, lengths/auto-OFF, `dry_run`, validated rejected/warnings) /
   `set_pattern_notes` (legacy alias behavior) / `clone_pattern` /
   `create_grid_kit` / `create_sid_kit` + `generate_drums` /
   `create_loom3_acid` / `generate_acid_line`.
3. **Shape:** `transform_pattern` (`transpose_diatonic`, `invert`, `retrograde`,
   `arpeggiate`, `legato`, `off_cleanup`, `quantize_to_scale`, `humanize` with
   `seed`/`timing`/`pan_jitter`, `groove` with
   `swing_ticks`/`accent_every`/`ghost_every`), `batch_transform` for
   multi-pattern edits in one undo step, `arrange_song` / `edit_arrangement`
   to build intro/A/B sections (lane overrides preserved by repeat/copy/move/
   reverse).
4. **Sound & samples:** `set_instrument_*` (per-layer full Sound Lab fields or
   `preset`), `add_layer`/`edit_layer`/`set_layer_type`/`remove_layer`,
   `apply_motion_recipe` (arps/vibrato/slides/filter/PWM curves), `analyze_timbre`
   for isolated tone feedback, `edit_sample` (auto-trim, stereo ops, loops),
   `slice_sample` (transient/grid/equal/manual → merged instrument, Instrument
   Group, or Group + GRID), `render_to_sample`, `remove_instruments`.
5. **Critique & mix:** run `analyze_composition` (alias `critique_song`) for a
   symbolic scorecard + `melody` critique + issues (scale fit, looped-note
   bleed, missing instruments, register overlap, dense parts, semitone clashes,
   melodic repetition/leaps, arrangement contrast, dynamics) and
   `critique_melody` on the lead, then `analyze_mix` / `analyze_masking` /
   `analyze_clipping` / `compare_stems` / `analyze_arrangement` for audio
   measurements. Act on the highest-severity feedback, then re-run the same
   analysis to verify. Use `get_routing`, `set_routing` and `set_automation`
   to add space (send A/B), sidechain pump
   (`duck_source`/`duck_depth`/`duck_release`), filter/volume/pan/PWM sweeps
   and macros; all render through the offline analyzer/exporters. Use
   `set_mixer` to store master volume, limiter and per-channel volume/pan/width/
   mute/solo on the song (both live and headless), then re-run the analysis.
6. **Deliver:** `export_wav`, `export_stems`, `export_midi`, `save_song`.

### Starters, drum GRIDs & preset metadata

- **`create_starter`** is the quickest path to a musical baseline. It replaces
  the current song (one undoable step) with a 2-pattern template (default
  4 bars/pattern, 64 rows), orders `[0,0,1,0]`, a mapped 10-voice drum-kit GRID
  with style groove and last-bar fill, bass, a 3-channel chord pad, lead/arp,
  scale lock, balanced channel volumes/pans and light reverb/delay sends.
  `style` is one of `techno`, `house`, `acid`, `synthwave`, `chiptune`, `dnb`,
  `hiphop`, `electro`; `key`, `scale`, `bpm`, `bars`, `channels` (15–32,
  default 16), `name` and `seed` are optional. The response returns `drums`
  mapping, melodic `instruments`, `progression_degrees`, `chord_bars`,
  `grid_index`, mixer layout hints and `suggested_next`.
- **`list_presets`** now returns `{index, name, model, role, tags, looped,
  needs_off, register, character, description}`. Use `role` (bass, lead, pad,
  keys, pluck, kick, snare, clap, hat, tom, perc, cymbal, fx, drum, arp),
  `model`, `looped` and `needs_off` filters rather than guessing from names;
  sustained/SID presets report `needs_off: true`.
- **`create_grid_kit`** accepts `kit` by name (or `kit_index`) and returns the
  full voice mapping in `voices: [{column, voice, instrument,
  instrument_name, channel, default_note, lane}]` plus `instrument_slots`.
- **`create_sid_kit`** accepts `kit` by name (`CHIP CLASSIC`, `CHIP DANCE`,
  `CHIP MELODIC`, `C64 3-VOICE`) or `kit_index`, and builds a live-SID
  Instrument Group + GRID with root notes per column and the song scale (or C
  MINOR lock on an untouched default song). **`create_grid_from_sid_presets`**
  does the same from `presets: ["SID Bass", ...]` (2–16 SID names from
  `list_presets model=Sid`) and optional `name`/`base_channel`. Both return
  `columns: [{column, ch, instrument, instrument_hex, instrument_name,
  root_note, root_note_num}]`, `group`, `scale`, and are one undo step. Each
  column stays a live Sound Lab SID patch editable with `set_sid_patch` /
  `set_instrument_params`.
- **`get_grid`** is the read-only inspector for any GRID: column/channel/
  instrument mapping, 16-character hit strings per page, lit step details
  (`note`, `level`, `instrument`, `fx`/`param`) and—for LOOM3 acid
  GRIDs—per-step gate/accent/slide/lock data.
- **`generate_drums`** writes a deterministic groove into a drum-kit GRID:
  choose `style`, `bars`, `start_page`, `clear`, `fill_last_bar`, `swing`
  (odd-step EDx delay) and optional per-voice 16-character `steps` overrides
  (`x` hit, `X` accent, `o`/`g` ghost, `.`/`-` rest, `1`–`8` velocity).
  It validates before mutating, is one undo step, and returns `steps_written`,
  `changed` and the voice mapping.

Every mutating tool records at most one labeled undo snapshot (only when the
song actually changes) and is deterministic for the same inputs. `write_track`
and `set_pattern_notes` validate every event before mutating: invalid events
come back in `rejected` with reasons and never partially edit the pattern;
`write_track` defaults `auto_off` to true, so looped/SID notes still open at a
pattern end get an OFF on the last free row, and `get_pattern` reports `vol` as
decoded tracker volume 0..64 (`vol_raw`/`vol_cmd` for non-volume commands).
Humanize timing and `groove` swing use the `EDx` note-delay
effect and skip cells whose effect column already holds another effect
(`timing_skipped`); `pan_jitter` uses `8xx` only when the effect column is free.
Stereo-only `edit_sample` operations return an error on mono layers without
pushing undo. Microphone recording is an interactive hardware/GUI feature and
is intentionally not exposed to headless MCP; bounce existing audio with
`render_to_sample` instead.

### MIDI export

`export_midi {path, scope?, pattern?, row_start?, row_end?, channels?, bpm?}` writes a Standard MIDI File (format 1, 96 PPQ, deterministic bytes). `scope` is `song` (default; full order list), `pattern` (one pattern from row 0) or `selection` (a row block compacted to start at row 0; channels default to all). Arranger lane overrides are flattened exactly like XM/Mod export. On the Orders screen, **MIDI** opens the same scopes plus **Current Channel Only** in a dialog. Timing maps exactly: one row = `speed * 4` MIDI ticks (24
tracker ticks per quarter note at `2.5/BPM` seconds per tick). Each up to 16
active tracker channels becomes its own track with a starting Program Change
(`instrument - 1`), CC7 volume (tracker volume column scaled 0–127), CC10 pan
(`8xx >> 1`), note on/off, `EDx` note-delay timing, a track name and order
markers (`ORD nn PAT nn`). Tempo is emitted from module BPM (or `bpm`); tempo changes, `Bxx`/`Dxx`
jumps/breaks and other effects (volume slides, `Cxx`, portamento, vibrato,
arpeggio) are not baked into the MIDI timeline.

### Samples, stereo & mixer surface

Stereo samples are first-class: `import_sample` keeps stereo WAV/MP3/FLAC as
interleaved stereo PCM, `get_instrument`/`list_instruments` report per-layer
channels/frames/peaks/loops, and `edit_sample` preserves both channels plus
exposes mid/side, swap, width scaling and mono downmix. `.loomtrak` projects
keep stereo losslessly (`STRS` chunk); `export_wav`/`export_stems` render the
stereo mixer; saving `.xm` and `export_mod` downmix stereo samples to mono.
`get_mixer_state` reports and `set_mixer` accepts per-channel `volume`
(0–200%, 100 = unity), `pan` (0–255, 128 = centre), stereo `width` (0–200%,
100 = normal), `mute`/`solo`, master volume (0–200) and limiter enabled/ceiling;
this mixer/limiter state is stored on the song module and persisted in
`.loomtrak` `MIXS` chunks, so loading another song loads its own mix. In
`--live` mode `set_mixer` also accepts the live `global_volume` and `swing`
performance controls.

## Routing, send buses & automation (MCP)

Routing data lives on the song module (and in `.loomtrak` `MIXR` chunks), so
offline analysis, WAV/stem renders and live playback all hear it identically:

- **`get_routing`** returns `channels` (`send_a`, `send_b`, `filter`,
  `duck_source`/`duck_depth`/`duck_release_ms`), `buses` (`delay`/`reverb`),
  `automation` lanes (`ch`, `param`, `points`), `macros` and `midi_map`.
- **`set_routing`** accepts any subset of:
  - `channels`: `[{ ch, send_a?, send_b?, filter?, duck_source? (0-based, -1 or "off"), duck_depth?, duck_release? }]`
  - `buses`: `{ delay: { enabled, sync, div, ms, feedback, tone, return_level }, reverb: { enabled, size, damp, predelay, return_level } }`
  - `macros`: `[{ index, value?, target? }]` where target is `none`, `mfx:0..11`, `send_a:ch`, `send_b:ch`, `filter:ch`, `return:0|1` or `duck:ch`
  All validation happens before the single undo snapshot; channel sends tap
  post-fader into wet-only Delay (A) / Reverb (B) buses whose returns join the
  master before Master FX and the limiter. Ducking triggers on source-channel
  note-ons and decays exponentially.
- **`set_automation`** accepts `{ lanes: [{ ch, param: "volume"|"pan"|"filter"|"pwm", points: [[row, value], ...] }], replace?: bool, clear?: bool }`.
  Point rows are absolute song rows (sum of primary pattern rows of preceding
  order slots); values are 0–100%. Values linearly interpolate between points
  and hold first/last values. Replacing a `(ch, param)` lane updates it in
  place; `replace: true` clears all lanes first.

Every mutating routing/automation call is deterministic and exactly one undo
snapshot. Invalid channel indices, macro targets or point values fail without
touching the song or undo stack.

## 2. In-App AI Assist Panel (`AI` button / ++ctrl+shift+i++)

Click the cyan **`AI`** button in the top tabs bar (right after `VIS`) or press
++ctrl+shift+i++ to open the retro VGA **AI Assist** modal.

![AI Assist Chat panel](../assets/screenshots/ai-assist.png)

### `CHAT` tab
- Wrapped color-coded conversation log (`YOU>`, tool lines in cyan, `AI >`,
  `ERR>`) with a vertical scrollbar; the mouse wheel scrolls the log up/down
  (new lines auto-follow at the bottom, scrolling up detaches), and the
  scrollbar track can be clicked or dragged.
- Quick starter prompt chips (`Acid 126 BPM`, `Analyze mix`, `Arrange & fix` — builds sections, grooves, then analyzes and fixes clipping/masking).
- Prompt input bar (`Enter` sends) with **`SEND`**, **`UNDO`**, and **`CLR`**;
  clicking inside the prompt (or a Settings text field) places the caret at
  that character so you can jump straight to the text you want to correct.
  Holding `Backspace`/`Delete` (or `Left`/`Right`) repeats after a short delay
  like a Linux prompt.
- **Live streaming & progress strip:** shows an animated spinner, elapsed
  timer, tool round (`R1/10`), current phase/tool call, live token count &
  **`tok/s`** (from SSE streaming chunks, `usage.completion_tokens`, or
  llama.cpp `timings.predicted_per_second`), streams partial replies directly
  into the log, and logs tool executions with durations as they complete.
- Runs the OpenAI-compatible tool loop (up to **10 tool rounds** per prompt) on
  a background thread against a snapshot of the song, live mixer/limiter state
  and song scale, and commits edits back as a **single undo step**
  (`"AI Assist"`). The system prompt guides the model through
  `get_agent_guide` → compose → analyze (mix/spectrum/masking/clipping/stems/
  arrangement) → refine → verify → export.
- **File-write confirmation:** tools that write files (`save_song`,
  `export_wav`, `export_mod`, `export_stems`, `export_midi`) pause before writing and show the
  action plus exact destination path. Press `Enter` / click **`ALLOW`** to
  approve or `Esc` / click **`DENY`** to refuse; denied writes are sent back to
  the model as a tool error, and closing the panel auto-denies any pending
  write. The MCP server exposes the same file tools directly to the connected
  agent without this prompt.
- Top-right badge displays `MCP LIVE :<port>` when the live bridge is active.

### Matching UI tools

The same deterministic engines power **Orders → `MIDI`** (Song / Pattern /
Selection MIDI export plus Current Channel Only, writing the same SMF type 1
files as `export_midi`), **Orders → `ANALYZE`** / `Ctrl+Shift+A` (six-tab Mix
Analysis report with MIX, SPECTRUM, MASKING, CLIPPING, STEMS, ARRANGE and
feedback, mirroring the six `analyze_*`/`compare_stems` tools), and
**Pattern Tools → HUMANIZE / GROOVE** (seed, timing, pan jitter and
swing/accent/ghost controls mirroring `transform_pattern`/`batch_transform`).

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
