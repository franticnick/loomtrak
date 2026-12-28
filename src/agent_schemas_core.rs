//! MCP/AI tool schemas for song lifecycle, metadata, patterns, matrix slots,
//! GRID kits, instruments/Sound Lab parameters, Master FX and exports.

use crate::agent_tool_schemas::{prop, tool_def};
use crate::json::Json;

pub(crate) fn tool_defs() -> Vec<Json> {
    vec![
        tool_def(
            "new_song",
            "Create a fresh empty module.",
            vec![
                ("channels", prop("integer", "Channel count (2..32).")),
                ("name", prop("string", "Song title (max 20 chars).")),
                ("bpm", prop("integer", "Tempo BPM (32..255).")),
                ("speed", prop("integer", "Ticks per row (1..31).")),
            ],
            vec![],
        ),

        tool_def(
            "create_starter",
            "Replace the song with a musical starter template: 2 patterns (4 bars each by default), orders [0,0,1,0], a mapped drum-kit GRID with groove and last-bar fill, bass, 3-channel chord pad, lead/arp, balanced mixer and light reverb/delay sends. Styles: techno, house, acid, synthwave, chiptune, dnb, hiphop, electro. One undo step.",
            vec![
                ("style", prop("string", "techno | house | acid | synthwave | chiptune | dnb | hiphop | electro (default techno).")),
                ("key", prop("string", "Root/key note (C, C#, D, ...; default C). Also accepts scale_root/root.")),
                ("scale", prop("string", "Built-in scale name from list_scales (default style-specific, usually MINOR; chiptune MAJOR).")),
                ("bpm", prop("integer", "Optional BPM override (32..255).")),
                ("bars", prop("integer", "Bars per pattern 2..16 (default 4; rows = bars*16).")),
                ("channels", prop("integer", "Total channels 15..32 (default 16: 10 kit + bass + 3 chord + lead).")),
                ("name", prop("string", "Song title (max 20 chars; default 'Starter <Style>').")),
                ("seed", prop("integer", "Variation seed for pattern 1 lead (default 1).")),
            ],
            vec![],
        ),

        tool_def(
            "load_song",
            "Load a .loomtrak, .xm, .mod, .s3m, .it, or .sid file.",
            vec![("path", prop("string", "File path to open."))],
            vec!["path"],
        ),

        tool_def(
            "save_song",
            "Save current song as .loomtrak (lossless) or .xm. AI Assist asks the user to confirm file writes.",
            vec![(
                "path",
                prop("string", "Destination path (optional if already saved)."),
            )],
            vec![],
        ),

        tool_def(
            "set_song_meta",
            "Update title, BPM, speed, channel count, linear flag, or song scale/lock.",
            vec![
                ("name", prop("string", "Song title.")),
                ("bpm", prop("integer", "BPM (32..255).")),
                ("speed", prop("integer", "Ticks per row (1..31).")),
                ("channels", prop("integer", "Channel count.")),
                ("linear", prop("boolean", "XM linear frequency table.")),
                (
                    "scale_root",
                    prop("string", "Root note name (C, C#, D, ..., B)."),
                ),
                ("scale", prop("string", "Scale name from list_scales.")),
                (
                    "scale_lock",
                    prop("boolean", "Enable/disable scale snapping."),
                ),
            ],
            vec![],
        ),

        tool_def(
            "add_custom_scale",
            "Create a custom scale (and optionally apply it to the song).",
            vec![
                ("name", prop("string", "Scale name (max 12 chars).")),
                (
                    "intervals",
                    Json::obj(vec![
                        ("type", Json::str("array")),
                        ("description", Json::str("Semitones 0..11 above root.")),
                    ]),
                ),
                (
                    "apply",
                    prop(
                        "boolean",
                        "Apply and lock this scale immediately (default true).",
                    ),
                ),
            ],
            vec!["name", "intervals"],
        ),

        tool_def(
            "create_pattern",
            "Create a new empty pattern and optionally append to orders.",
            vec![
                ("rows", prop("integer", "Row count (default 64).")),
                (
                    "add_to_order",
                    prop("boolean", "Append to orders (default true)."),
                ),
            ],
            vec![],
        ),

        tool_def(
            "set_pattern_notes",
            "Atomic pattern note/FX writer (legacy name; same validated engine as write_track, auto_off defaults false). Notes are C-3/F#4/OFF; vol is tracker volume 0..64. Returns applied/rejected/warnings/snapped_notes; invalid events never partially mutate the pattern.",
            vec![
                ("pattern", prop("integer", "Pattern index (default first order pattern).")),
                ("ch", prop("integer", "Optional default 0-based channel for events without ch.")),
                ("ins", prop("integer", "Optional default 1-based instrument for note events (decimal 1..=128 or UI hex string like \"0D\" = 13).")),
                (
                    "clear_channels",
                    Json::obj(vec![
                        ("type", Json::str("array")),
                        (
                            "description",
                            Json::str("Optional 0-based channels to clear first."),
                        ),
                    ]),
                ),
                (
                    "snap_to_scale",
                    prop("boolean", "Snap written notes to the song scale (alias: quantize_to_scale/snap_notes_to_scale; default: follow song scale lock)."),
                ),
                ("quantize_to_scale", prop("boolean", "Alias for snap_to_scale.")),
                ("snap_notes_to_scale", prop("boolean", "Alias for snap_to_scale.")),
                ("key", prop("string", "Optional root override for degree/roman input (defaults to song key).")),
                ("scale", prop("string", "Optional scale override for degree/roman input (defaults to song scale).")),
                ("dry_run", prop("boolean", "Validate and report without mutating or pushing undo.")),
                (
                    "events",
                    Json::obj(vec![
                        ("type", Json::str("array")),
                        (
                            "description",
                            Json::str("Objects with row (or bar/beat/step), ch, note? OR notes?[] OR degree? (1-based scale degree, optional octave 0..7, string accidentals like 'b3') OR roman?/chord? ('i','V7','ivsus4', optional voicing/inversion/octave) across consecutive channels, ins?, vol? 0..64 (or vol_raw), fx?, param?, length?/length_beats?. An ins-only event (no note/vol/fx) retargets an existing cell's instrument while preserving its note, velocity and FX; ins accepts a 1-based decimal slot or UI hex string like \"0D\"."),
                        ),
                    ]),
                ),
            ],
            vec!["events"],
        ),

        tool_def(
            "write_track",
            "Preferred high-level atomic pattern writer: readable notes, scale degrees (degree + octave), roman-numeral chords (roman:'i'/'V7' + voicing/inversion), chords across channels, bar/beat/step or row addressing, note lengths that emit OFF, auto_off closing looped patches at pattern end, tracker vol 0..64, quantize_to_scale/snap_notes_to_scale, dry_run, and detailed applied/rejected/warnings/snapped_notes. Rows: 4 per beat, 16 per bar.",
            vec![
                ("pattern", prop("integer", "Pattern index (default first order pattern).")),
                ("ch", prop("integer", "Optional default 0-based channel for events without ch.")),
                ("ins", prop("integer", "Optional default 1-based instrument for note events (decimal 1..=128 or UI hex string like \"0D\" = 13).")),
                (
                    "clear_channels",
                    Json::obj(vec![
                        ("type", Json::str("array")),
                        ("description", Json::str("Optional 0-based channels to clear first.")),
                    ]),
                ),
                (
                    "snap_to_scale",
                    prop("boolean", "Snap notes to the song scale (aliases: quantize_to_scale/snap_notes_to_scale; default: follow song scale lock); snapped_notes reports changes."),
                ),
                ("quantize_to_scale", prop("boolean", "Alias for snap_to_scale.")),
                ("snap_notes_to_scale", prop("boolean", "Alias for snap_to_scale.")),
                ("key", prop("string", "Optional root override for degree/roman input (defaults to song key).")),
                ("scale", prop("string", "Optional scale override for degree/roman input (defaults to song scale).")),
                (
                    "auto_off",
                    prop("boolean", "Close looped/SID notes still open at pattern end with OFF (default true)."),
                ),
                ("dry_run", prop("boolean", "Validate and report without mutating or pushing undo.")),
                (
                    "events",
                    Json::obj(vec![
                        ("type", Json::str("array")),
                        (
                            "description",
                            Json::str("Objects: row OR bar+beat?+step? (bar*16+beat*4+step); ch?; note? OR notes?[] chord (one note per consecutive channel from ch, or explicit channels[]) OR degree? (1-based scale degree + optional octave, e.g. 1, 5, 'b3') OR roman?/chord? (e.g. 'i','V7','ivsus4','bVII' with optional voicing/inversion/octave; writes chord tones across consecutive channels or channels[]); ins? (1-based decimal or UI hex string like \"0D\"; an ins-only event retargets an existing cell's instrument and preserves its note, velocity and FX); vol? 0..64; vol_raw?; fx?; param?; length? (rows) or length_beats? (emits OFF at row+length); per-event quantize_to_scale/snap_to_scale override."),
                        ),
                    ]),
                ),
            ],
            vec!["events"],
        ),

        tool_def(
            "set_matrix_slot",
            "Set primary pattern or per-channel overrides on a song Arranger slot (auto-extends orders up to 256 if slot >= length).",
            vec![
                ("slot", prop("integer", "0-based order slot (0..255).")),
                ("primary_pattern", prop("integer", "Primary pattern index.")),
                (
                    "lanes",
                    Json::obj(vec![
                        ("type", Json::str("array")),
                        (
                            "description",
                            Json::str(
                                "Objects with ch and ref ('primary', 'off', or pattern index).",
                            ),
                        ),
                    ]),
                ),
            ],
            vec!["slot"],
        ),

        tool_def(
            "set_matrix_orders",
            "Replace the full song Arranger/order sequence in one call.",
            vec![
                (
                    "orders",
                    Json::obj(vec![
                        ("type", Json::str("array")),
                        (
                            "description",
                            Json::str("Ordered list of pattern indices (1..256 entries)."),
                        ),
                    ]),
                ),
                (
                    "clear_overrides",
                    prop(
                        "boolean",
                        "Clear existing per-channel lane overrides (default true).",
                    ),
                ),
            ],
            vec!["orders"],
        ),

        tool_def(
            "delete_matrix_slot",
            "Delete a song Arranger/order slot (shifts lane overrides; keeps at least 1 slot).",
            vec![("slot", prop("integer", "0-based order slot to delete."))],
            vec!["slot"],
        ),

        tool_def(
            "create_grid_kit",
            "Attach a built-in 10-voice drum kit (Kick, Snare, Clap, Closed Hat, Open Hat, Low Tom, High Tom, Rim, Cowbell, Cymbal) as instruments + GRID columns. Kits: 0=BOOM, 1=PUNCH, 2=LO-FI, 3=ELECTRO, 4=CRUNCH. Returns the full voice -> instrument slot -> channel mapping in 'voices'.",
            vec![
                ("kit", prop("string", "Kit name: BOOM | PUNCH | LO-FI | ELECTRO | CRUNCH (alternative to kit_index).")),
                ("kit_index", prop("integer", "Kit index 0..4 (default 0).")),
                (
                    "base_channel",
                    prop("integer", "Optional 0-based start channel."),
                ),
            ],
            vec![],
        ),

        tool_def(
            "create_sid_kit",
            "Create a curated ChipTune/SID kit: live SID instruments (editable Sound Lab presets) in a sidebar Instrument Group plus a GRID with sensible per-column root notes and song-scale defaults. Kits: CHIP CLASSIC, CHIP DANCE, CHIP MELODIC, C64 3-VOICE. Returns grid_index/name/group/base_channel/columns (instrument, root_note, ch) and scale. One undo step.",
            vec![
                ("kit", prop("string", "SID kit name: CHIP CLASSIC | CHIP DANCE | CHIP MELODIC | C64 3-VOICE (alternative to kit_index).")),
                ("kit_index", prop("integer", "Kit index 0..3 (default 0=CHIP CLASSIC).")),
                ("base_channel", prop("integer", "Optional 0-based start channel.")),
            ],
            vec![],
        ),

        tool_def(
            "create_grid_from_sid_presets",
            "Create a custom SID kit GRID from Sound Lab ChipTune/SID preset names (2-16 presets): allocates free slots, creates live SID instruments in a sidebar Instrument Group, builds a GRID with automatic root notes and applies the song scale (or C MINOR default). One undo step.",
            vec![
                ("presets", Json::obj(vec![
                    ("type", Json::str("array")),
                    ("description", Json::str("2-16 Sound Lab SID preset names from list_presets (model=Sid), e.g. [\"SID Bass\",\"SID Lead\",\"SID Arp\",\"SID Snare\"]. Order becomes GRID column order.")),
                ])),
                ("name", prop("string", "Optional Instrument Group / GRID name (default 'SID KIT').")),
                ("base_channel", prop("integer", "Optional 0-based start channel.")),
            ],
            vec!["presets"],
        ),

        tool_def(
            "generate_drums",
            "Generate a deterministic drum pattern into a drum-kit GRID (create_grid_kit): styles basic|house|techno|acid|synthwave|dnb|hiphop|electro, optional custom 16-step strings per voice (x=hit, X=accent, o/g=ghost, . or - = rest, 1..8=velocity), bars, swing (EDx ticks), last-bar fill. Clears affected grid rows by default. One undo step.",
            vec![
                ("grid_index", prop("integer", "Drum GRID index (default first non-acid GRID).")),
                ("pattern", prop("integer", "Pattern index (default first order pattern).")),
                ("style", prop("string", "basic | house | techno | acid | synthwave | dnb | hiphop | electro (default basic).")),
                ("bars", prop("integer", "Number of 16-step bars/pages to generate (default all pages of the pattern).")),
                ("start_page", prop("integer", "0-based starting page (default 0).")),
                ("clear", prop("boolean", "Clear affected grid rows first (default true).")),
                ("fill_last_bar", prop("boolean", "Add a snare 16th roll + tom fill in the last bar (default false).")),
                ("swing", prop("integer", "Optional odd-step EDx note delay 0..15 ticks (also accepts swing_ticks).")),
                ("steps", prop("object", "Optional overrides per voice: {kick:'x...x...', snare:'....x...', closed_hat, open_hat, low_tom, high_tom, rim, cowbell, cymbal, clap}; each 16 chars.")),
            ],
            vec![],
        ),

        tool_def(
            "create_loom3_acid",
            "Create a LOOM3 ACID bass instrument & GRID (optionally generate a riff).",
            vec![
                ("base_channel", prop("integer", "Optional 0-based channel.")),
                (
                    "generate",
                    prop(
                        "boolean",
                        "Generate initial 16-step acid line (default true).",
                    ),
                ),
                ("seed", prop("integer", "Random seed.")),
            ],
            vec![],
        ),

        tool_def(
            "generate_acid_line",
            "Generate a 16-step acid bassline on a LOOM3 ACID grid using the active scale.",
            vec![
                ("grid_index", prop("integer", "Grid index.")),
                ("pattern", prop("integer", "Pattern index.")),
                ("page", prop("integer", "16-step page index.")),
                ("seed", prop("integer", "Random seed.")),
            ],
            vec![],
        ),

        tool_def(
            "get_instrument",
            "Inspect an instrument slot (1-based decimal; UI hex 0D = slot 13): mix fields, envelopes, LOOM3/Sound Lab/SID patch knobs, and per-layer sample details (channels, frames, peaks, loops, model and full generator params object).",
            vec![("slot", prop("integer", "1-based decimal instrument slot 1..=128 (or UI hex string like \"0D\" = 13)."))],
            vec!["slot"],
        ),

        tool_def(
            "set_grid_column_instrument",
            "Change the instrument assigned to a GRID column (equivalent to the GRID PICK button): updates the column mapping and remaps existing hits in that column's channel from the old default instrument to the new slot. Also use list_instruments/get_grid for slot_hex/instrument_hex labels (UI 0D = decimal 13). One undo step (or dry_run).",
            vec![
                ("grid_index", prop("integer", "GRID index (default 0).")),
                ("column", prop("integer", "0-based GRID column index (see get_grid columns[].column).")),
                ("instrument", prop("integer", "New 1-based instrument slot 1..=128 (decimal or UI hex string like \"0D\" = 13).")),
                ("dry_run", prop("boolean", "Validate and report without mutating or pushing undo.")),
            ],
            vec!["column", "instrument"],
        ),

        tool_def(
            "replace_instrument",
            "Retarget existing pattern notes from one instrument slot to another across the whole song, one pattern, or one channel; preserves notes, velocity and FX. UI hex labels are accepted (e.g. from \"0D\" = decimal 13); slots are 1-based decimal integers. One undo step (or dry_run). For a GRID column mapping use set_grid_column_instrument.",
            vec![
                ("from", prop("integer", "1-based instrument slot to replace (decimal 1..=128 or UI hex string like \"0D\" = 13).")),
                ("to", prop("integer", "1-based replacement instrument slot (decimal 1..=128 or UI hex string like \"0D\" = 13).")),
                ("pattern", prop("integer", "Optional 0-based pattern index (omit for all patterns).")),
                ("channel", prop("integer", "Optional 0-based channel filter (alias: ch).")),
                ("dry_run", prop("boolean", "Report what would change without mutating or pushing undo.")),
            ],
            vec!["from", "to"],
        ),

        tool_def(
            "list_effects",
            "List all LoomTrak tracker effect codes (0..Z, E1..EE, X1/X2, Y/Z LOOM3 cutoff/res) with descriptions and defaults.",
            vec![
                ("code", prop("string", "Optional exact code filter (e.g. 'Z', 'E9', 'A').")),
                ("category", prop("string", "Optional category substring filter.")),
            ],
            vec![],
        ),

        tool_def(
            "set_instrument_synth",
            "Populate an instrument slot (1-based decimal; UI hex 0D = slot 13) from a Sound Lab preset.",
            vec![
                ("slot", prop("integer", "1-based decimal instrument slot 1..=128 (or UI hex string like \"0D\").")),
                ("preset", prop("string", "Preset name from list_presets.")),
                ("name", prop("string", "Optional custom instrument name.")),
            ],
            vec!["slot", "preset"],
        ),

        tool_def(
            "set_instrument_params",
            "Edit instrument mix/envelope settings (name, volume, panning, finetune, relative_note, fadeout, envelopes) and ANY layer's full Sound Lab parameters (synth/drum/fx/sid/acid) via flat keys or nested params/synth/drum/fx/sid/acid objects; applies preset; auto re-renders generated layers. Slots are 1-based decimal; layers 0-based (default 0). Use layer_name for the layer name and name for the instrument name.",
            vec![
                ("slot", prop("integer", "1-based decimal instrument slot 1..=128 (or UI hex string like \"0D\").")),
                ("layer", prop("integer", "0-based target layer index (default 0).")),
                ("name", prop("string", "Instrument name (max 22 chars).")),
                ("layer_name", prop("string", "Layer/sample name (max 22 chars).")),
                ("preset", prop("string", "Apply a Sound Lab preset matching the target layer's model.")),
                ("params", prop("object", "Nested full Sound Lab params object (same shape returned per layer by get_instrument).")),
                ("volume", prop("integer", "Layer volume 0..64.")),
                ("panning", prop("integer", "Layer panning 0..255.")),
                ("finetune", prop("integer", "Layer finetune -128..127.")),
                ("relative_note", prop("integer", "Layer relative note offset -96..95.")),
                ("fadeout", prop("integer", "Key-off fadeout 0..32768.")),
                ("vol_env_enabled", prop("boolean", "Enable volume envelope.")),
                ("pan_env_enabled", prop("boolean", "Enable panning envelope.")),
                ("seed", prop("integer", "Generator random seed 0..65535.")),
                ("looped", prop("boolean", "Synth looped/held waveform.")),
                ("waveform", prop("integer", "Synth waveform 0..4 (SID 0..7, acid 0/1 or saw/square).")),
                ("brightness", prop("integer", "Synth harmonics 1..16.")),
                ("pulse_width", prop("integer", "Synth/SID pulse width (5..95 / 1..99).")),
                ("sub_mix", prop("integer", "Synth sub oscillator mix 0..64.")),
                ("pitch_start", prop("integer", "Synth pitch start -48..48.")),
                ("pitch_end", prop("integer", "Synth pitch end -48..48.")),
                ("pitch_time_ms", prop("integer", "Synth pitch sweep time 0..500 ms.")),
                ("attack_ms", prop("integer", "Synth attack ms 0..300.")),
                ("decay_pct", prop("integer", "Synth decay percent 0..100.")),
                ("synth_length_ms", prop("integer", "Synth render length 40..2000 ms.")),
                ("drum_pitch_start", prop("integer", "Drum start pitch Hz 20..2000.")),
                ("drum_pitch_end", prop("integer", "Drum end pitch Hz 20..1000.")),
                ("drum_pitch_decay", prop("integer", "Drum pitch decay ms 5..1000.")),
                ("drum_length_ms", prop("integer", "Drum length 20..2000 ms.")),
                ("drum_body_decay", prop("integer", "Drum body decay ms 5..2000.")),
                ("noise_mix", prop("integer", "Drum noise mix 0..100.")),
                ("noise_decay", prop("integer", "Drum noise decay ms 5..2000.")),
                ("noise_tone", prop("integer", "Drum noise tone 0..100.")),
                ("click", prop("integer", "Drum transient click 0..64.")),
                ("fx_duration_ms", prop("integer", "FX duration ms 100..2000.")),
                ("fx_start_hz", prop("integer", "FX start Hz 40..4000.")),
                ("fx_end_hz", prop("integer", "FX end Hz 40..4000.")),
                ("fx_tone_mix", prop("integer", "FX tone mix 0..64.")),
                ("fx_filter", prop("integer", "FX filter 5..100.")),
                ("sid", prop("object", "Optional nested SID fields object: model/chip, clock, waveform, pulse_width, attack, decay, sustain, release, cutoff, resonance, filter_mode, filter_env_amount, filter_env_decay, pwm_rate, pwm_depth, legato, ring_mod, sync, mod_pitch. Flat SID keys are also accepted at the top level.")),
                ("acid", prop("object", "LOOM3 acid fields: waveform, tuning, cutoff, resonance, env_mod, decay, accent, drive, pre_drive, filter_attack, amp_decay, amp_release, slide_time, key_track, accent_decay, pulse_width, sub_level (also accepted flat at top level).")),
            ],
            vec!["slot"],
        ),

        tool_def(
            "set_loom3_params",
            "Tune a LOOM3 ACID instrument (waveform, tuning, cutoff, resonance, env_mod, decay, accent, drive plus extended filter/envelope/slide/oscillator/shaping parameters) and re-render its patch sample. Slots are 1-based decimal; UI hex 0D = slot 13.",
            vec![
                ("slot", prop("integer", "1-based decimal LOOM3 instrument slot (or UI hex string like \"0D\").")),
                ("waveform", prop("string", "'saw' or 'square' (or 0/1).")),
                ("tuning", prop("integer", "Semitone tuning -24..24.")),
                ("cutoff", prop("integer", "Filter cutoff 0..100.")),
                ("resonance", prop("integer", "Filter resonance 0..100.")),
                ("env_mod", prop("integer", "Filter env modulation 0..100.")),
                ("decay", prop("integer", "Filter env decay 0..100.")),
                ("accent", prop("integer", "Accent depth 0..100.")),
                ("drive", prop("integer", "Post-filter overdrive 0..100.")),
                ("pre_drive", prop("integer", "Pre-filter overdrive/saturation 0..100.")),
                ("filter_attack", prop("integer", "Filter envelope attack 0..100 (25 = 2.5ms, 100 = 200ms).")),
                ("amp_decay", prop("integer", "Amplitude decay while held 0..100 (100 = hold, 0 = 50ms, 99 = 1.5s).")),
                ("amp_release", prop("integer", "Amplitude release after OFF 0..100 (25 = 12ms, 100 = 1s).")),
                ("slide_time", prop("integer", "Slide/glide RC time 0..100 (50 = 22ms, 100 = ~311ms).")),
                ("key_track", prop("integer", "Filter key tracking 0..100%.")),
                ("accent_decay", prop("integer", "Accent excitation/charge decay 0..100 (50 = 280ms).")),
                ("pulse_width", prop("integer", "Square-wave pulse width 5..95% (default 56).")),
                ("sub_level", prop("integer", "Sine sub-oscillator level one octave down 0..100.")),
            ],
            vec!["slot"],
        ),

        tool_def(
            "set_sid_patch",
            "Edit a live ChipTune/SID patch: targets a legacy instrument SID patch, or a SID generator layer (layer:<index>, or the first SID layer when layer is omitted). Accepts flat fields, nested sid/params objects, and full SID fields. Creates a legacy patch on an empty slot. Slots are 1-based decimal; layers 0-based.",
            vec![
                ("slot", prop("integer", "1-based decimal instrument slot 1..=128 (or UI hex string like \"0D\").")),
                ("layer", prop("integer", "Optional 0-based SID layer index.")),
                ("name", prop("string", "Optional instrument name.")),
                ("model", prop("integer", "0=6581, 1=8580 (alias chip).")),
                ("clock", prop("integer", "0=PAL, 1=NTSC.")),
                ("waveform", prop("integer", "0..7 (TRI..NOISE).")),
                ("pulse_width", prop("integer", "Pulse width 1..99.")),
                ("attack", prop("integer", "Attack nibble 0..15.")),
                ("decay", prop("integer", "Decay nibble 0..15.")),
                ("sustain", prop("integer", "Sustain nibble 0..15.")),
                ("release", prop("integer", "Release nibble 0..15.")),
                ("cutoff", prop("integer", "11-bit filter cutoff 0..2047.")),
                ("resonance", prop("integer", "Resonance nibble 0..15.")),
                ("filter_mode", prop("integer", "0=off,1=LP,2=BP,3=HP,4=notch.")),
                ("filter_env_amount", prop("integer", "Filter env sweep -100..100.")),
                ("filter_env_decay", prop("integer", "Filter env decay frames 0..255.")),
                ("pwm_rate", prop("integer", "PWM LFO speed 0..255.")),
                ("pwm_depth", prop("integer", "PWM LFO depth 0..100.")),
                ("legato", prop("boolean", "Legato pitch changes without retrigger.")),
                ("ring_mod", prop("boolean", "Ring modulation (triangle).")),
                ("sync", prop("boolean", "Hard oscillator sync.")),
                ("mod_pitch", prop("integer", "Modulator pitch relative to note -48..48.")),
                ("sid", prop("object", "Optional nested SID fields object.")),
                ("params", prop("object", "Optional nested params object.")),
            ],
            vec!["slot"],
        ),

        tool_def(
            "import_sample",
            "Import a WAV, MP3 or FLAC audio file into a 1-based instrument slot (preserving pitch via rel_note/finetune).",
            vec![
                ("slot", prop("integer", "1-based instrument slot.")),
                ("path", prop("string", "Path to .wav, .mp3, or .flac file.")),
                ("name", prop("string", "Optional instrument/sample name.")),
                ("loop_mode", prop("string", "'none', 'forward', or 'pingpong'.")),
                ("loop_start", prop("integer", "Optional loop start frame.")),
                ("loop_length", prop("integer", "Optional loop length frames.")),
                ("volume", prop("integer", "Sample volume 0..64.")),
                ("panning", prop("integer", "Sample panning 0..255.")),
                ("layer", prop("boolean", "Append as extra sample layer instead of replacing (default false).")),
            ],
            vec!["slot", "path"],
        ),

        tool_def(
            "set_master_fx",
            "Configure the retro Master FX bus (Drive/Crush, Delay, Reverb).",
            vec![
                ("enabled", prop("boolean", "Master FX on/off.")),
                ("drive_on", prop("boolean", "Drive stage on/off.")),
                ("drive", prop("integer", "Drive 0..100.")),
                ("bits", prop("integer", "Bit depth 4..16.")),
                ("crush", prop("integer", "Sample-rate crush 0..100.")),
                ("drive_tone", prop("integer", "Drive tone 0..100.")),
                ("delay_on", prop("boolean", "Delay stage on/off.")),
                ("delay_sync", prop("boolean", "Tempo-sync delay.")),
                ("delay_div", prop("integer", "Delay division index.")),
                ("delay_ms", prop("integer", "Delay time ms.")),
                ("delay_fb", prop("integer", "Delay feedback 0..95.")),
                ("delay_tone", prop("integer", "Delay tone 0..100.")),
                ("delay_mix", prop("integer", "Delay mix 0..100.")),
                ("reverb_on", prop("boolean", "Reverb stage on/off.")),
                ("reverb_size", prop("integer", "Reverb size 0..100.")),
                ("reverb_damp", prop("integer", "Reverb damping 0..100.")),
                ("reverb_predelay", prop("integer", "Reverb pre-delay ms.")),
                ("reverb_mix", prop("integer", "Reverb mix 0..100.")),
            ],
            vec![],
        ),

        tool_def(
            "export_wav",
            "Render and save a 16-bit stereo WAV. AI Assist asks the user to confirm file writes.",
            vec![
                ("path", prop("string", "Output .wav path.")),
                ("rate", prop("integer", "Sample rate Hz.")),
                ("duration", prop("number", "Max seconds.")),
            ],
            vec!["path"],
        ),

        tool_def(
            "export_mod",
            "Export current song as a 4-channel ProTracker MOD. AI Assist asks the user to confirm file writes.",
            vec![("path", prop("string", "Output .mod path."))],
            vec!["path"],
        ),

    ]
}
