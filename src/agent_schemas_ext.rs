//! MCP/AI tool schemas for extended editing, arrangement/routing, mixer,
//! sample/group operations, stem/MIDI export and transport.

use crate::agent_tool_schemas::{prop, tool_def};
use crate::json::Json;

pub(crate) fn tool_defs() -> Vec<Json> {
    vec![
        tool_def(
            "export_midi",
            "Export song, one pattern, or a pattern row/channel selection as a Standard MIDI File (SMF type 1, 96 PPQ, one track per active channel, order markers, EDx note delays, volume/pan CCs). AI Assist asks the user to confirm file writes.",
            vec![
                ("path", prop("string", "Output .mid path.")),
                ("scope", prop("string", "'song' (default full order list), 'pattern' (one pattern), or 'selection' (row_start..row_end block of pattern, compacted to row 0).")),
                ("pattern", prop("integer", "0-based pattern index for pattern/selection scope (default 0).")),
                ("row_start", prop("integer", "selection: start row (default 0).")),
                ("row_end", prop("integer", "selection: exclusive end row (default pattern rows).")),
                ("channels", prop("array", "Optional 0-based tracker channels to include; for selection defaults to all channels.")),
                ("bpm", prop("integer", "Optional tempo override 32..255 (default module BPM).")),
            ],
            vec!["path"],
        ),

        tool_def(
            "set_instrument_envelope",
            "Configure volume/panning envelope breakpoints, sustain/loop flags, and instrument vibrato.",
            vec![
                ("slot", prop("integer", "1-based instrument slot.")),
                (
                    "vol_env",
                    prop("object", "{ enabled?, points?:[[tick,val],...], sustain?, sustain_enabled?, loop_start?, loop_end?, loop_enabled? }"),
                ),
                (
                    "pan_env",
                    prop("object", "{ enabled?, points?:[[tick,val],...], sustain?, sustain_enabled?, loop_start?, loop_end?, loop_enabled? }"),
                ),
                (
                    "vibrato",
                    prop("object", "{ kind?:0..3, sweep?:0..255, depth?:0..15, rate?:0..63 }"),
                ),
            ],
            vec!["slot"],
        ),

        tool_def(
            "clone_pattern",
            "Duplicate an existing pattern into a new slot (optionally inserting into orders).",
            vec![
                ("source", prop("integer", "Source pattern index (default order 0).")),
                ("add_to_order", prop("boolean", "Append cloned pattern to orders (default true).")),
                ("insert_at", prop("integer", "Optional 0-based order position to insert at.")),
            ],
            vec![],
        ),

        tool_def(
            "batch_transform",
            "Apply one transform op (transpose, transpose_diatonic, invert, retrograde, arpeggiate, legato, off_cleanup, quantize_to_scale, scale_velocity, humanize, groove, rotate, clear, euclidean, resize) across multiple patterns (or all) in ONE undo step. Accepts 'patterns' array or omits to target every pattern; same op parameters as transform_pattern plus optional pattern.",
            vec![
                ("patterns", prop("array", "0-based pattern indices to transform (omit for all patterns).")),
                ("pattern", prop("integer", "Single pattern fallback when 'patterns' is omitted.")),
                ("op", prop("string", "transpose | transpose_diatonic | invert | retrograde | arpeggiate | legato | off_cleanup | quantize_to_scale | scale_velocity | humanize | groove | rotate | clear | euclidean | resize")),
                ("ch", prop("integer", "Optional 0-based channel.")),
                ("channels", prop("array", "Optional 0-based channel indices.")),
                ("row_start", prop("integer", "Optional start row (per pattern).")),
                ("row_end", prop("integer", "Optional exclusive end row (per pattern).")),
                ("semitones", prop("integer", "Transpose semitones.")),
                ("snap_to_scale", prop("boolean", "Transpose scale-awareness override (aliases: quantize_to_scale/snap_notes_to_scale).")),
                ("key", prop("string", "Optional scale root override for diatonic/invert/arpeggiate/quantize.")),
                ("scale", prop("string", "Optional scale override.")),
                ("degrees", prop("integer", "Diatonic transpose steps (alias steps/scale_steps for transpose_diatonic).")),
                ("axis", prop("string", "Inversion pivot note/degree for invert.")),
                ("chord", prop("string", "Arpeggio chord for arpeggiate (major/minor/sus2/sus4/dim/aug/maj7/min7/dom7).")),
                ("intervals", prop("array", "Custom arpeggio semitone intervals [0,x,y,...] 0..15.")),
                ("force", prop("boolean", "Arpeggiate overwrites existing FX (default true).")),
                ("low", prop("string", "Optional pitch floor for diatonic/invert (note or byte).")),
                ("high", prop("string", "Optional pitch ceiling for diatonic/invert (note or byte).")),
                ("factor", prop("number", "Velocity scale multiplier.")),
                ("offset", prop("integer", "Velocity additive offset.")),
                ("amount", prop("integer", "Humanize velocity jitter 1..32.")),
                ("timing", prop("integer", "Humanize note-delay jitter 0..15 ticks.")),
                ("pan_jitter", prop("integer", "Humanize panning jitter 0..64 around center.")),
                ("swing_ticks", prop("integer", "Groove: delay odd rows 0..15 ticks.")),
                ("accent_every", prop("integer", "Groove: accent every N rows (0=off, default 4).")),
                ("accent_offset", prop("integer", "Groove: row offset inside accent cycle.")),
                ("accent", prop("integer", "Groove: velocity delta -32..32.")),
                ("ghost_every", prop("integer", "Groove: ghost-note cycle length (0=off).")),
                ("ghost_offset", prop("integer", "Groove: row offset inside ghost cycle.")),
                ("ghost_vel", prop("integer", "Groove: max ghost velocity 0..64.")),
                ("seed", prop("integer", "Random seed for humanize.")),
                ("rows", prop("integer", "Row count for resize or shift for rotate.")),
                ("steps", prop("integer", "Euclidean total steps.")),
                ("hits", prop("integer", "Euclidean hit count.")),
                ("stride", prop("integer", "Euclidean row stride.")),
                ("note", prop("string", "Note for euclidean hits.")),
                ("ins", prop("integer", "1-based instrument for euclidean hits.")),
                ("vol", prop("integer", "Velocity for euclidean hits.")),
            ],
            vec!["op"],
        ),

        tool_def(
            "arrange_song",
            "Build the order list from sections [{pattern, repeats?}] (repeats 1..64, max 256 slots), optionally keeping existing lane overrides; one undo step.",
            vec![
                ("sections", prop("array", "[{pattern:0-based, repeats?:1}] sections to play in order.")),
                ("clear_overrides", prop("boolean", "Clear Arranger lane overrides (default true).")),
            ],
            vec!["sections"],
        ),

        tool_def(
            "edit_arrangement",
            "Edit order slots and their Arranger lanes: op repeat|copy (start,end,times?,insert_at?), move (start,end,to), remove (start,end), reverse (start,end).",
            vec![
                ("op", prop("string", "repeat | copy | move | remove | reverse")),
                ("start", prop("integer", "0-based start slot.")),
                ("end", prop("integer", "Exclusive end slot (default start+1).")),
                ("times", prop("integer", "repeat/copy: copies to insert 1..16 (default 1).")),
                ("insert_at", prop("integer", "repeat/copy: insertion slot (default end).")),
                ("to", prop("integer", "move: destination start in the resulting order list.")),
            ],
            vec!["op", "start"],
        ),

        tool_def(
            "transform_pattern",
            "Bulk musical transform on a pattern/channel/row range (transpose/transpose_diatonic/invert/retrograde/arpeggiate/legato/off_cleanup/quantize_to_scale; humanize adds deterministic velocity/timing/pan jitter; groove adds swing/accent/ghost patterns).",
            vec![
                ("pattern", prop("integer", "Pattern index (default order 0).")),
                ("op", prop("string", "transpose | transpose_diatonic | invert | retrograde | arpeggiate | legato | off_cleanup | quantize_to_scale | scale_velocity | humanize | groove | rotate | clear | euclidean | resize")),
                ("ch", prop("integer", "Optional 0-based channel (omit for all).")),
                ("channels", prop("array", "Optional 0-based channel indices (alternative to ch), e.g. [1,2] for a block selection.")),
                ("row_start", prop("integer", "Optional start row (default 0).")),
                ("row_end", prop("integer", "Optional exclusive end row.")),
                ("semitones", prop("integer", "Transpose semitones; non-octave values step through the scale when scale LOCK or snap_to_scale is active.")),
                ("snap_to_scale", prop("boolean", "Explicit override: true = scale-aware transpose (scale steps; nearest-note snap for 0 or octave shifts), false = chromatic. Omit to follow the song scale LOCK; aliases: quantize_to_scale/snap_notes_to_scale.")),
                ("key", prop("string", "Optional scale root override for diatonic/invert/arpeggiate/quantize.")),
                ("scale", prop("string", "Optional scale override.")),
                ("degrees", prop("integer", "Diatonic transpose steps (alias steps/scale_steps for transpose_diatonic).")),
                ("axis", prop("string", "Inversion pivot note/degree for invert (default first note in range).")),
                ("chord", prop("string", "Arpeggio chord for arpeggiate (major/minor/sus2/sus4/dim/aug/maj7/min7/dom7).")),
                ("intervals", prop("array", "Custom arpeggio semitone intervals [0,x,y,...] 0..15.")),
                ("force", prop("boolean", "Arpeggiate overwrites existing FX (default true).")),
                ("low", prop("string", "Optional pitch floor for diatonic/invert (note or byte).")),
                ("high", prop("string", "Optional pitch ceiling for diatonic/invert (note or byte).")),
                ("drop_leading", prop("boolean", "off_cleanup: also remove OFFs before any note in range (default false).")),
                ("factor", prop("number", "Velocity scale multiplier.")),
                ("offset", prop("integer", "Velocity additive offset.")),
                ("amount", prop("integer", "Humanize velocity jitter 1..32.")),
                ("timing", prop("integer", "Humanize note-delay jitter 0..15 ticks (EDx).")),
                ("pan_jitter", prop("integer", "Humanize pan jitter 0..64 around center (8xx when effect free).")),
                ("seed", prop("integer", "Random seed for humanize.")),
                ("swing_ticks", prop("integer", "Groove: delay odd rows 0..15 ticks (EDx).")),
                ("accent_every", prop("integer", "Groove: accent every N rows (0=off, default 4).")),
                ("accent_offset", prop("integer", "Groove: row offset in accent cycle.")),
                ("accent", prop("integer", "Groove: velocity delta -32..32.")),
                ("ghost_every", prop("integer", "Groove: ghost-note cycle length (0=off).")),
                ("ghost_offset", prop("integer", "Groove: row offset in ghost cycle.")),
                ("ghost_vel", prop("integer", "Groove: max ghost velocity 0..64.")),
                ("rows", prop("integer", "Row count for resize or shift for rotate.")),
                ("steps", prop("integer", "Euclidean total steps (default 16).")),
                ("hits", prop("integer", "Euclidean hit count.")),
                ("stride", prop("integer", "Row stride for euclidean (default 1).")),
                ("note", prop("string", "Note for euclidean hits (default C-4).")),
                ("ins", prop("integer", "1-based instrument for euclidean hits.")),
                ("vol", prop("integer", "Velocity 0..64 for euclidean hits.")),
            ],
            vec!["op"],
        ),

        tool_def(
            "edit_sample",
            "Edit a sample layer in-place: DC remove, auto-trim silence (trim_silence), crop, reverse, stereo tools (swap_channels, ms_encode, ms_decode, stereo_width, stereo_to_mono), fades, normalize, loop points, sample_map. Order: dc -> trim_silence -> trim_start/end -> reverse -> stereo ops -> fades -> normalize -> loop.",
            vec![
                ("slot", prop("integer", "1-based instrument slot.")),
                ("layer", prop("integer", "0-based sample layer (default 0).")),
                ("dc_remove", prop("boolean", "Remove DC offset.")),
                ("trim_silence", prop("boolean", "Auto-trim leading/trailing silence.")),
                ("trim_threshold", prop("number", "Auto-trim threshold ratio 0.0001..0.25 (default 0.002).")),
                ("trim_start", prop("integer", "Trim start frame (after auto-trim).")),
                ("trim_end", prop("integer", "Trim exclusive end frame (after auto-trim).")),
                ("reverse", prop("boolean", "Reverse sample PCM.")),
                ("swap_channels", prop("boolean", "Swap L/R stereo channels.")),
                ("ms_encode", prop("boolean", "Encode stereo L/R to Mid/Side (L=M, R=S).")),
                ("ms_decode", prop("boolean", "Decode Mid/Side back to L/R.")),
                ("stereo_width", prop("number", "Scale side signal 0.0..4.0 (0.75 narrow, 1.25 wide, stereo only).")),
                ("stereo_to_mono", prop("boolean", "Downmix stereo layer to mono.")),
                ("fade_in_frames", prop("integer", "Fade-in length in frames.")),
                ("fade_out_frames", prop("integer", "Fade-out length in frames.")),
                ("normalize", prop("boolean", "Normalize peak level.")),
                ("target_peak", prop("number", "Normalize target 0.05..1.0 (default 0.95).")),
                ("loop_mode", prop("string", "'none', 'forward', or 'pingpong'.")),
                ("loop_start", prop("integer", "Loop start frame.")),
                ("loop_length", prop("integer", "Loop length frames.")),
                ("sample_map", prop("array", "Optional [{ note:0..95, layer:0..N }] map overrides.")),
            ],
            vec!["slot"],
        ),

        tool_def(
            "slice_sample",
            "Slice a sample/region (mode: transient, grid, equal or manual) into 2..16 stereo-preserving pieces. Destination 'instrument' (default) creates one pitch-compensated sample-map instrument from C-4; destination 'group' creates one instrument per slice in a new sidebar InstrumentGroup and with create_grid:true also builds a GRID over new channels from that group; destination 'layers' replaces the source layer with one layer per slice inside the same instrument mapped from C-4 (parity with the Sample Editor Slice dialog). Undoable.",
            vec![
                ("slot", prop("integer", "1-based source instrument slot.")),
                ("layer", prop("integer", "0-based source layer (default 0).")),
                ("start_frame", prop("integer", "Optional region start frame.")),
                ("end_frame", prop("integer", "Optional exclusive region end frame.")),
                ("mode", prop("string", "'transient' (default), 'grid', 'equal' or 'manual'.")),
                ("max_slices", prop("integer", "Transient max slices 2..16 (default 16).")),
                ("sensitivity", prop("number", "Transient sensitivity 1.0..9.0 in 0.1 steps (default 5.0; 9.0 catches quiet hits).")),
                ("grid_div", prop("integer", "Beat-grid division 0..4: 1/16, 1/8, 1/4, 1/2, 1 BAR (default 4).")),
                ("grid_step", prop("string", "Beat-grid step by name: '1/16', '1/8', '1/4', '1/2' or '1bar' (overrides grid_div).")),
                ("equal_parts", prop("integer", "Equal mode piece count 2..16 (default 4).")),
                ("markers", prop("array", "Manual mode absolute frame markers (source frames inside the region, at least 64 frames apart).")),
                ("normalize", prop("boolean", "Normalize every slice peak to 0.95 (default false).")),
                ("zero_snap", prop("boolean", "Snap interior slice boundaries to quiet zero crossings within 2 ms (default false).")),
                ("edge_fade", prop("boolean", "Apply 1.5 ms fade-in/out edges to each slice (default false).")),
                ("destination", prop("string", "'instrument' (default, merged sample map), 'group' (one instrument per slice in a sidebar group) or 'layers' (replace the source layer with one layer per slice in the same instrument, mapped from C-4).")),
                ("create_grid", prop("boolean", "With destination 'group': create a GRID from the new group and grow channels (default false).")),
                ("dest_slot", prop("integer", "Optional empty 1-based destination instrument slot for destination 'instrument'.")),
            ],
            vec!["slot"],
        ),

        tool_def(
            "render_to_sample",
            "Bounce a pattern, one isolated channel of a pattern, or the full song offline through the mixer into a new stereo sample (44.1 kHz default, 120 s cap). Destination new/empty slot or existing slot; optionally layer; undoable.",
            vec![
                ("scope", prop("string", "'pattern' (default), 'channel', or 'song'.")),
                ("pattern", prop("integer", "0-based pattern for pattern/channel scope (default 0).")),
                ("ch", prop("integer", "0-based channel for 'channel' scope.")),
                ("rate", prop("integer", "Sample rate Hz 8000..96000 (default 44100).")),
                ("max_seconds", prop("number", "Bounce length cap 1..120 s (default 30).")),
                ("normalize", prop("boolean", "Normalize peak to 0.95 (default false).")),
                ("dest_slot", prop("integer", "Optional 1-based destination instrument slot (empty to create new).")),
                ("as_layer", prop("boolean", "Append as a new layer instead of replacing (default false).")),
                ("name", prop("string", "Optional sample/instrument name (max 22 chars).")),
            ],
            vec![],
        ),

        tool_def(
            "remove_instruments",
            "Clear multiple instrument slots (samples, maps, envelopes, patches) in ONE undo step; pattern notes stay.",
            vec![("slots", prop("array", "1-based instrument slots to remove, e.g. [1,3,5]."))],
            vec!["slots"],
        ),

        tool_def(
            "set_groups",
            "Create or replace sidebar channel_groups and instrument_groups.",
            vec![
                ("channel_groups", prop("array", "[{ name, start, count, collapsed? }]")),
                ("instrument_groups", prop("array", "[{ name, start, count, collapsed? }]")),
            ],
            vec![],
        ),

        tool_def(
            "apply_master_fx_preset",
            "List or apply a built-in Master FX preset (omit 'preset' to list names).",
            vec![("preset", prop("string", "Preset name (case-insensitive substring)."))],
            vec![],
        ),

        tool_def(
            "export_stems",
            "Bounce individual active channel WAV stems into a directory. AI Assist asks the user to confirm file writes.",
            vec![
                ("dir", prop("string", "Output directory path.")),
                ("prefix", prop("string", "Filename prefix (default 'stem').")),
                ("rate", prop("integer", "Sample rate Hz (default 44100).")),
                ("duration", prop("number", "Max seconds (default 30).")),
            ],
            vec!["dir"],
        ),

        tool_def(
            "set_mixer",
            "Adjust the song's master_volume (0..200), limiter (enabled/ceiling_db), restart_pos and per-channel volume (0..200)/pan (0..255)/width (0..200)/mute/solo. Stored in .loomtrak (MIXS) in headless and live mode; global_volume and swing are live-GUI performance controls.",
            vec![
                ("global_volume", prop("integer", "Global volume 0..64 (--live only).")),
                ("master_volume", prop("integer", "Master volume 0..200 (default 100).")),
                ("swing", prop("integer", "Row-pair swing percent 20..80 (50=straight; --live only).")),
                ("restart_pos", prop("integer", "Song loop restart order.")),
                ("limiter_enabled", prop("boolean", "Master lookahead limiter on/off.")),
                ("limiter_ceiling_db", prop("number", "Limiter ceiling dB (e.g. -0.2, -1.0, -3.0, -6.0).")),
                (
                    "channels",
                    prop(
                        "array",
                        "[{ ch, volume?:0..200 (100=unity), pan?:0..255 (128=center), width?:0..200 (100=normal), mute?:bool, solo?:bool }]",
                    ),
                ),
            ],
            vec![],
        ),

        tool_def(
            "get_routing",
            "Inspect per-channel sends (Delay A / Reverb B), low-pass filter, sidechain ducking, send bus settings, automation lanes, macros and MIDI mappings.",
            vec![],
            vec![],
        ),

        tool_def(
            "set_routing",
            "Set per-channel send_a/send_b/filter/ducking, shared Delay/Reverb bus parameters and macro values/targets in one undo step.",
            vec![
                (
                    "channels",
                    prop(
                        "array",
                        "[{ ch, send_a?:0..100, send_b?:0..100, filter?:0..100 (100=open), duck_source?:0..N-1 | -1 | 'off', duck_depth?:0..100, duck_release?:10..2000 ms }]",
                    ),
                ),
                (
                    "buses",
                    prop(
                        "object",
                        "{ delay: { enabled, sync, div:0..5, ms:40..1500, feedback:0..92, tone:0..100, return_level:0..100 }, reverb: { enabled, size:0..100, damp:0..100, predelay:0..80, return_level:0..100 } }",
                    ),
                ),
                (
                    "macros",
                    prop(
                        "array",
                        "[{ index:0..7, value?:0..100, target?: 'none'|'mfx:0..11'|'send_a:ch'|'send_b:ch'|'filter:ch'|'return:0|1'|'duck:ch' }]",
                    ),
                ),
            ],
            vec![],
        ),

        tool_def(
            "set_automation",
            "Create or replace song-timeline automation envelopes (volume/pan/filter/PWM) as breakpoints over absolute song rows; one undo step.",
            vec![
                (
                    "lanes",
                    prop(
                        "array",
                        "[{ ch, param:'volume'|'pan'|'filter'|'pwm', points:[[row,value],...] or [{row,value},...] }]",
                    ),
                ),
                ("replace", prop("boolean", "Clear all existing lanes before adding (default false).")),
                ("clear", prop("boolean", "Remove all automation lanes.")),
            ],
            vec![],
        ),

        tool_def(
            "transport",
            "Live GUI playback & screen control (requires --live): play_song | play_pattern | stop | pause | jump_order | switch_screen | mute | solo | unsolo_all.",
            vec![
                ("action", prop("string", "play_song | play_pattern | stop | pause | jump_order | switch_screen | mute | solo | unsolo_all")),
                ("order", prop("integer", "Order slot for jump_order / play_song.")),
                ("pattern", prop("integer", "Pattern index for play_pattern.")),
                ("ch", prop("integer", "0-based channel for mute/solo.")),
                ("enabled", prop("boolean", "Optional explicit mute/solo state.")),
                ("screen", prop("string", "pattern | instrument | sample | song | matrix | grid | jam | vis")),
            ],
            vec!["action"],
        ),

    ]
}
