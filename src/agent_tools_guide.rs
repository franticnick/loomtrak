//! Iterative composition guide payload for `AgentSession` (`get_agent_guide`).

use crate::agent_api::AgentSession;
use crate::json::Json;
use crate::model::MAX_CHANNELS;

impl AgentSession {
    pub(crate) fn get_agent_guide(&self) -> Json {
        let m = &self.module;
        let ch_count = m.channels.min(MAX_CHANNELS);
        let mut note_cells = 0usize;
        let mut active_channels = Vec::new();
        for ch in 0..ch_count {
            let mut ch_notes = 0usize;
            for slot in 0..m.orders.len() {
                let rows = m
                    .pattern_at(m.pattern_for_order(slot))
                    .map(|p| p.rows)
                    .unwrap_or(0);
                for row in 0..rows {
                    let cell = m.arranger_cell(slot, ch, row);
                    if (1..=96).contains(&cell.note) {
                        ch_notes += 1;
                    }
                }
            }
            note_cells += ch_notes;
            if ch_notes > 0 {
                active_channels.push(ch as i64);
            }
        }
        let mut total_layers = 0usize;
        let mut stereo_layers = 0usize;
        let mut used_instruments = 0usize;
        for ins in &m.instruments {
            if !ins.is_unused_slot() {
                used_instruments += 1;
            }
            for smp in &ins.samples {
                if !smp.is_empty() {
                    total_layers += 1;
                    if smp.is_stereo() {
                        stereo_layers += 1;
                    }
                }
            }
        }
        let mut suggested = Vec::new();
        if note_cells == 0 {
            suggested.push(Json::str(
                "The song has no notes yet: for a fast high-quality start call create_starter {style:'techno'|'house'|'acid'|'synthwave'|'chiptune'|'dnb'|'hiphop'|'electro'}, then refine with analyze_composition. Or build from scratch: create_grid_kit + generate_drums, then write_track (chords, lengths, auto-OFF).",
            ));
        } else {
            if !m.grids.is_empty() {
                suggested.push(Json::str(
                    "Inspect drum GRID layout/steps with get_grid; rewrite grooves with generate_drums {style, bars, steps, fill_last_bar, swing}.",
                ));
            }
            suggested.push(Json::str(
                "Run get_scale to align harmony, analyze_composition (alias critique_song) and critique_melody for contour/intervals/scale fit/repetition/phrase lengths/tension plus concrete suggested edits; fix the highest-severity issue and re-run.",
            ));
            suggested.push(Json::str(
                "Run analyze_mix to read LUFS/true peak/crest/spectrum/clipping, then follow its feedback codes; re-run after every change to verify.",
            ));
            if m.orders.len() <= 1 {
                suggested.push(Json::str(
                    "Only one order slot exists: use clone_pattern + arrange_song/edit_arrangement to build intro/A/B sections and contrast.",
                ));
            }
            if active_channels.len() >= 2 {
                suggested.push(Json::str(
                    "Run analyze_masking and compare_stems to catch competing channels and confirm stems sum cleanly to the pre-master mix.",
                ));
            }
            suggested.push(Json::str(
                "Apply one focused change (transform_pattern groove/humanize, batch_transform, set_master_fx or live set_mixer), analyze again, then export MIDI/WAV/stems when satisfied.",
            ));
        }
        let workflow = vec![
            Json::obj(vec![
                ("stage", Json::str("1. Inspect")),
                (
                    "tools",
                    Json::Array(vec![
                        "get_agent_guide",
                        "get_song_summary",
                        "get_mixer_state",
                        "get_routing",
                        "list_instruments",
                        "get_instrument",
                        "get_pattern",
                        "get_grid",
                        "get_matrix_orders",
                        "list_scales",
                        "get_scale",
                        "list_presets",
                        "list_effects",
                    ]
                    .into_iter()
                    .map(Json::str)
                    .collect()),
                ),
                (
                    "note",
                    Json::str("Orient first: instrument slots are 1-based decimal, patterns/channels/rows/order slots are 0-based; UI Pattern/GRID instrument labels are 2-digit hex (0D = decimal slot 13) and list_instruments/get_pattern/get_grid return slot_hex/ins_hex/instrument_hex alongside decimal numbers (hex strings like \"0D\" are accepted in slot/ins/instrument fields). list_presets returns role/tags/looped/needs_off/register; get_grid shows a GRID's voice/instrument/channel mapping and page steps."),
                ),
            ]),
            Json::obj(vec![
                ("stage", Json::str("2. Compose")),
                (
                    "tools",
                    Json::Array(vec![
                        "create_starter",
                        "create_pattern",
                        "get_scale",
                        "set_grid_scale",
                        "write_progression",
                        "generate_chords",
                        "generate_bassline",
                        "generate_arp",
                        "generate_melody",
                        "develop_motif",
                        "write_track",
                        "set_pattern_notes",
                        "clone_pattern",
                        "transform_pattern",
                        "batch_transform",
                        "replace_instrument",
                        "create_grid_kit",
                        "create_sid_kit",
                        "create_grid_from_sid_presets",
                        "generate_drums",
                        "create_loom3_acid",
                        "generate_acid_line",
                        "set_instrument_synth",
                        "import_sample",
                        "slice_sample",
                    ]
                    .into_iter()
                    .map(Json::str)
                    .collect()),
                ),
                (
                    "note",
                    Json::str("Fast start: create_starter {style, key, scale, bpm, bars} builds a full 2-pattern song with drum-kit GRID, bass, chords and lead plus a balanced mix; inspect/edit it with get_grid/write_track/transform_pattern. Theory first: get_scale/describe_scale prints the scale's notes, degrees, diatonic triads/7ths and common progressions; write_progression writes roman/degree chords across channels with voicings, voice-leading, range limits and optional bass roots; generate_chords/generate_bassline/generate_arp/generate_melody and develop_motif are deterministic, seeded, one-undo, dry_run-capable generators; set_grid_scale sets a GRID's scale like the UI picker. write_track accepts degree:3 or roman:'i'/'V7' chords and quantize_to_scale/snap_notes_to_scale; transform_pattern adds transpose_diatonic, invert, retrograde, arpeggiate, legato and off_cleanup. For manual parts prefer write_track: row or bar/beat/step positions (16 rows/bar, 4 rows/beat), chords via notes[] across consecutive channels, length/length_beats for OFF, tracker vol 0..64, auto_off for looped patches, snap_to_scale, dry_run and rejected/warnings. An ins-only write_track event (no note/vol/fx) retargets an existing cell's instrument while preserving its note/velocity/FX; replace_instrument bulk-replaces one instrument slot across the song/pattern/channel. generate_drums programs a drum-kit GRID from styles or custom 16-step patterns. create_sid_kit builds a curated CHIPTUNE/SID GRID (CHIP CLASSIC, CHIP DANCE, CHIP MELODIC, C64 3-VOICE); create_grid_from_sid_presets builds a custom SID kit GRID from 2-16 SID preset names with automatic root notes and scale defaults; both keep live editable SID patches and one undo step."),
                ),
            ]),
            Json::obj(vec![
                ("stage", Json::str("3. Sound design & samples")),
                (
                    "tools",
                    Json::Array(vec![
                        "set_instrument_params",
                        "set_instrument_envelope",
                        "set_loom3_params",
                        "set_sid_patch",
                        "add_layer",
                        "edit_layer",
                        "set_layer_type",
                        "remove_layer",
                        "apply_motion_recipe",
                        "analyze_timbre",
                        "set_grid_column_instrument",
                        "replace_instrument",
                        "edit_sample",
                        "slice_sample",
                        "render_to_sample",
                        "remove_instruments",
                        "set_groups",
                    ]
                    .into_iter()
                    .map(Json::str)
                    .collect()),
                ),
                (
                    "note",
                    Json::str("Mixed-layer instruments (up to 16 layers): add_layer adds a synth/drum/fx/sid/acid/audio layer (preset + full Sound Lab params or a WAV/MP3/FLAC path), edit_layer edits any 0-based layer index (metadata, loop fields, preset, full generator params, or type conversion), set_layer_type converts a layer, remove_layer deletes one layer and remaps sample_map; get_instrument returns every layer with its full params object. set_instrument_params/set_sid_patch accept layer:<index> and full Sound Lab fields (nested synth/drum/fx/sid/acid/acid objects or flat keys). analyze_timbre/analyze_instrument renders an isolated note or pattern channel and reports attack/decay, spectral centroid, band energy, stereo width, RMS/peak and harmonic/noise character. apply_motion_recipe writes arpeggio 0xy, vibrato 4xy, pitch slide 1xx/2xx/3xx or filter/PWM automation curves. edit_sample covers auto-trim (trim_silence), crop/reverse/fades/normalize, loops and stereo ops; render_to_sample bounces a pattern/channel/song into a stereo sample. slice_sample supports transient/grid/equal/manual modes with sensitivity/max_slices/grid_step/parts/markers, normalize/zero_snap/edge_fade, and destination:\"group\" to create one instrument per slice in an Instrument Group with optional create_grid:true (GRID + channels), matching the Slice Sample dialog. set_grid_column_instrument changes a GRID column's instrument like the PICK button (remapping existing hits); replace_instrument retargets existing notes from one instrument slot to another (decimal slots or UI hex strings like \"0D\")."),
                ),
            ]),
            Json::obj(vec![
                ("stage", Json::str("4. Arrange & groove")),
                (
                    "tools",
                    Json::Array(vec![
                        "arrange_song",
                        "edit_arrangement",
                        "set_matrix_slot",
                        "set_matrix_orders",
                        "delete_matrix_slot",
                        "transform_pattern (groove/humanize/diatonic/invert/retrograde/arpeggiate/legato/off_cleanup)",
                        "batch_transform",
                        "apply_motion_recipe",
                        "set_routing",
                        "set_automation",
                    ]
                    .into_iter()
                    .map(Json::str)
                    .collect()),
                ),
                (
                    "note",
                    Json::str("arrange_song builds orders from [{pattern,repeats}]; edit_arrangement repeat/copy/move/remove/reverse preserves lane overrides. set_routing shapes per-channel sends/filters/ducking, buses and macros; set_automation draws song-row volume/pan/filter/PWM envelopes."),
                ),
            ]),
            Json::obj(vec![
                ("stage", Json::str("5. Analyze & iterate")),
                (
                    "tools",
                    Json::Array(vec![
                        "analyze_composition",
                        "critique_melody",
                        "analyze_timbre",
                        "analyze_mix",
                        "analyze_spectrum",
                        "analyze_masking",
                        "analyze_clipping",
                        "compare_stems",
                        "analyze_arrangement",
                    ]
                    .into_iter()
                    .map(Json::str)
                    .collect()),
                ),
                (
                    "note",
                    Json::str("analyze_composition (alias critique_song) is symbolic and fast: scorecard + issues with locations/suggestions for scale fit, looped-note bleed, missing instruments, register overlap, dense parts, semitone clashes, melody repetition/leaps, arrangement contrast and dynamics; its melody array adds per-pattern/channel contour, interval stats, scale fit, repetition, phrase lengths, rhythmic density, tension/resolution and concrete suggested edits. critique_melody runs the same critique on one channel/pattern; analyze_timbre/analyze_instrument gives isolated sound-design feedback; analyze_mix/others render offline through the real engine with deterministic feedback. Act on highest severity first."),
                ),
            ]),
            Json::obj(vec![
                ("stage", Json::str("6. Deliver")),
                (
                    "tools",
                    Json::Array(vec![
                        "export_wav",
                        "export_stems",
                        "export_midi",
                        "save_song",
                        "undo",
                        "redo",
                    ]
                    .into_iter()
                    .map(Json::str)
                    .collect()),
                ),
                (
                    "note",
                    Json::str("AI Assist asks the user to confirm every file write (save_song/export_*); undo/redo manage edit history."),
                ),
            ]),
        ];
        let rules = vec![
            "Every mutating tool creates at most one undo snapshot (only when the song changes); call undo to revert the last edit.",
            "write_track/set_pattern_notes validate all events before mutating: invalid events are returned in 'rejected' with reasons and never partially edit. vol is tracker velocity 0..64 (vol_raw is a raw XM byte); get_pattern returns decoded 'vol' 0..64. length/length_beats emits OFF; write_track auto_off (default true) closes looped/SID notes at pattern end; dry_run previews without mutating.",
            "Note addressing: 4 rows per beat, 16 rows per bar. write_track event row = bar*16 + beat*4 + step; chords use notes[] one per consecutive channel starting at ch (or explicit channels[]).",
            "create_starter replaces the song with a tested template (one undo step): inspect its layout from the response (drums mapping, instruments, progression_degrees, chord_bars), then refine parts with write_track/transform_pattern or replace grooves with generate_drums. Use list_presets role/needs_off filters to pick sounds by role; sustained/SID presets require OFF or length/auto_off.",
            "create_grid_kit returns voices: [{voice, instrument, instrument_name, channel, lane}]; generate_drums targets that kit GRID (styles basic|house|techno|acid|synthwave|dnb|hiphop|electro, custom 16-char steps per voice, fill_last_bar, swing); get_grid is the read-only inspector for mapping and per-page hits/acid steps.",
            "create_sid_kit builds a curated ChipTune/SID kit GRID (CHIP CLASSIC, CHIP DANCE, CHIP MELODIC, C64 3-VOICE); create_grid_from_sid_presets builds a custom SID kit GRID from 2-16 SID preset names. Each column is a live Sound Lab SID patch with sensible root notes; both return columns/tone roots/scale and use one undo step.",
            "Read-only inspection/analysis tools (including get_agent_guide, analyze_*, compare_stems, get_mixer_state) never modify the song or undo stack.",
            "Transforms are deterministic: pass 'seed' to humanize for repeatable jitter; groove is fully rule-based. New transforms: transpose_diatonic (steps/degrees), invert (axis), retrograde, arpeggiate (chord/intervals effect), legato, off_cleanup, quantize_to_scale; batch_transform applies one transform across patterns as a single undo step.",
            "Deterministic generators (write_progression, generate_melody/bassline/arp/chords, develop_motif) are seeded, accept dry_run, validate before mutating and create at most one undo step. generate_melody/generate_bassline/generate_arp/generate_chords default to clearing only their target channel range; pass clear:false to layer onto existing cells.",
            "Scale & harmony: get_scale describes the active/supplied scale (degrees, note names/octaves, diatonic triads/7ths, common progressions). write_track events accept degree/octave or roman/chord (+ voicing/inversion) and top-level quantize_to_scale/snap_notes_to_scale; set_grid_scale updates a GRID's scale. Voice chords with write_progression (voicing, inversion, voice_leading, range_low/high, bass_channel) or generate_chords.",
            "Layer editing: layers are 0-based; add_layer/edit_layer/set_layer_type/remove_layer are one undo step and dry_run-capable. Full Sound Lab params can be nested under synth/drum/fx/sid/acid or passed flat; get_instrument returns a params object per layer. set_instrument_params accepts layer:<index> and preset; analyze_timbre/analyze_instrument is read-only and renders through the real engine.",
            "Humanize timing and groove swing use the tracker note-delay effect (EDx) and skip cells already using another effect; pan_jitter uses 8xx only when the effect column is free.",
            "Analysis is deterministic offline rendering at the chosen rate/seconds with the session MixSnapshot and limiter state. In --live mode it uses the GUI mixer/limiter; headless defaults apply otherwise.",
            "set_mixer stores master volume, limiter state, restart_pos and per-channel volume/pan/width/mute/solo in the song (MIXS) in both headless and --live sessions; global_volume and swing are live GUI performance controls.",
            "AI Assist runs up to 10 tool rounds per prompt; keep each round purposeful and inspect tool output before the next edit.",
            "MIDI export is SMF type 1 at 96 PPQ: one track per up to 16 active channels, markers at each order, EDx note delays, 7/8xx mapped to CC7/CC10; tempo/jump effects are not baked into note timing.",
            "Routing: channel send_a/send_b levels feed shared wet-only Delay/Reverb buses post-fader; channel filter is a per-channel low-pass (100=open); ducking triggers on source-channel note-ons and decays with release_ms; automation rows are absolute song rows (slots sum their primary pattern rows) and hold first/last values. get_routing reads everything; set_routing and set_automation each create one undo step.",
            "Microphone recording is an interactive hardware/GUI workflow and is intentionally not exposed to headless MCP tools; bounce/render existing audio with render_to_sample instead.",
        ];
        let mix_targets = Json::obj(vec![
            (
                "lufs_integrated",
                Json::str(
                    "roughly -16 to -10 LUFS for a finished mix; -14 is a common streaming target",
                ),
            ),
            ("true_peak_db", Json::str("aim for -1 dBTP or lower")),
            (
                "crest_factor_db",
                Json::str("around 8-16 dB for dynamic material; under 5 dB can feel squashed"),
            ),
            (
                "raw_over_frames",
                Json::str("0; if > 0 the raw mix clips without the limiter"),
            ),
            (
                "stereo_correlation",
                Json::str("above -0.05; negative values risk mono cancellation"),
            ),
            (
                "masking_overlap_pct",
                Json::str("keep channel pairs below ~55% overlap unless intentionally layered"),
            ),
        ]);
        let composition_playbook = Json::obj(vec![
            (
                "start_here",
                Json::Array(
                    vec![
                        "1) get_scale {key, scale} (or describe_scale) to see notes, degrees, diatonic chords and common progressions. 2) write_progression with roman numerals (e.g. ['i','VI','III','VII']) on a pad channel and bass_channel for roots. 3) generate_melody/generate_bassline/generate_arp or write_track for parts. 4) develop_motif for phrases. 5) critique_melody + analyze_composition, then analyze_mix and analyze_timbre. Use dry_run on generators first and inspect written/changed/warnings.",
                    ]
                    .into_iter()
                    .map(Json::str)
                    .collect(),
                ),
            ),
            (
                "scale_and_chord_tables",
                Json::obj(vec![
                    (
                        "degree_numbers",
                        Json::str("Degrees are 1-based (1=tonic, 2=supertonic, 3=mediant, 4=subdominant, 5=dominant, 6=submediant, 7=leading tone); 8 = tonic an octave up. Roman numerals: uppercase = major/dominant, lowercase = minor/diminished; prefix b/# for borrowed roots (bVII, bIII, #iv); suffix 7, maj7, min7, sus2, sus4, add9, 9, dim, aug."),
                    ),
                    (
                        "diatonic_triads",
                        Json::str("Major: I ii iii IV V vi vii° | Natural minor: i ii° III iv v VI VII | Dorian: i ii III IV v vi° VII | Mixolydian: I ii iii° IV v vi VII | Phrygian: i bII bIII iv v° VI vii | Lydian: I II iii #iv° V vi vii | Harmonic minor: i ii° III+ iv V VI vii° | Melodic minor: i ii III+ IV V vi° vii°."),
                    ),
                    (
                        "diatonic_sevenths",
                        Json::str("Major: Imaj7 ii7 iii7 IVmaj7 V7 vi7 viiø7 | Natural minor: i7 iiø7 IIImaj7 iv7 v7 VImaj7 VII7 | Dorian: i7 ii7 IIImaj7 IV7 v7 viø7 VIImaj7 | Mixolydian: I7 ii7 iiiø7 IVmaj7 v7 vi7 VIImaj7 | Harmonic minor: i(maj7) iiø7 III+maj7 iv7 V7 VImaj7 vii°7."),
                    ),
                    (
                        "voicings",
                        Json::str("triad (default 3-note), 7th/7/seventh, sus/sus4, sus2, add9, 9th; use inversion 0..n-1 and voice_leading:true with octave + range_low/range_high for smooth pads; automatic bass roots via bass_channel/bass_octave."),
                    ),
                    (
                        "common_progressions",
                        Json::obj(vec![
                            ("major_pop", Json::str("[I V vi IV] [I IV V I] [vi IV I V] [I vi IV V] [ii V I] [IV I V vi]")),
                            ("minor_dark", Json::str("[i VI III VII] [i iv v i] [i VII VI VII] [i VI iv V] [i iv VII III] [i III VII VI]")),
                            ("modes", Json::str("Dorian [i IV i VII] / [i IV v i]; Mixolydian [I VII IV I] / [I bVII IV V]; Phrygian [i bII i bVII]; Lydian [I II I vi]; harmonic minor [i iv V i] / [i VI ii° V i].")),
                            ("jazz_neo_soul", Json::str("[ii7 V7 Imaj7] [Imaj7 vi7 ii7 V7] [i7 iv7 bVIImaj7 IIImaj7] [IVmaj7 iii7 ii7 i7]")),
                            ("blues_rock", Json::str("[I7 IV7 I7 V7] [i7 iv7 i7 v7]")),
                            ("note", Json::str("Call get_scale for the exact Roman labels and chord qualities in your active scale (including custom scales).")),
                        ]),
                    ),
                ]),
            ),
            (
                "register_separation",
                Json::obj(vec![
                    ("sub_bass", Json::str("C-1..C-2 (energy below 80 Hz; keep mono, short or controlled notes)")),
                    ("bass", Json::str("C-2..C-3 roots, fifths, octave bounces, approach tones; avoid melodic clutter with the lead")),
                    ("low_pad", Json::str("C-3..C-4 wide chords, slow attacks, long sustains")),
                    ("chords_keys", Json::str("C-4..C-5 comping stabs/arps with voice-leading; leave the middle open when the lead is busy")),
                    ("lead_melody", Json::str("C-4..C-6 (typically C-5..C-6 for brightness); keep a 3-9 semitone core and occasional leaps")),
                    ("sparkle_fx", Json::str("C-6..C-7 echoes, arp tops, transitions; quiet and sparse")),
                    ("drums", Json::str("Kick/808 C-3..C-4, snare/clap C-4..C-5, hats/shakers C-5..C-6 (or consistent kit roots in the GRID)")),
                    ("rule", Json::str("Avoid overlapping medians between two pitched parts unless intentionally layered; pan layers apart (e.g. pad wide, lead centered, arp 30% side, bass/sub center).")),
                ]),
            ),
            (
                "motif_development",
                Json::obj(vec![
                    ("build", Json::str("A motif is 3-5 notes over 1-2 bars with a clear rhythm cell (short-long, dotted, or rest at the end). State it, then vary it every 1-2 bars instead of writing unrelated runs.")),
                    ("recipes", Json::str("develop_motif {op:'sequence',steps:1..3} moves the phrase up/down diatonically; {op:'invert'} mirrors around an axis; {op:'retrograde'} reverses order; {op:'augment',factor:2} / {op:'diminish',factor:0.5} stretches/compresses rhythm; {op:'ornament',ornament:'passing'|'neighbor'|'trill'} adds connective tones; ops:[...] chains them and target_channel/target_row places the answer.")),
                    ("generator", Json::str("Or call generate_melody {bars, phrase_bars:2, repetition:true, variation:'mixed'|'sequence'|'inversion'|'call_response', motif:[...], max_leap, contour:'arch', seed}. Use a different seed for a contrasting B section.")),
                    ("call_and_response", Json::str("Lead states a 2-bar question ending on a hanging tone (degree 2 or 5); answer in the next 2 bars a step or register away, often inverted/retrograde, ending resolved on degree 1. Keep rests before the answer, and let bass/pad hold while the lead rests. On one melody channel use varied repeats; across two channels use generate_melody + develop_motif to keep the dialogue clear.")),
                ]),
            ),
            (
                "genre_sound_design",
                Json::obj(vec![
                    ("techno", Json::str("124-134 BPM: 4-on-floor kick, 16th hats with offbeat open hat, offbeat/rolling bass C-2..C-3, resonant saw/square acid line or arp, minor pad/stab [i VI III VII]; tight kick, wide reverb on stabs, sidechain pad/bass lightly.")),
                    ("house", Json::str("120-126 BPM: 4-on-floor kick, clap on beats 2 & 4, offbeat open hat, bouncing octave bass, piano/organ 7th stabs [ii7 V7 Imaj7] or [IVmaj7 iii7 ii7 i7], pluck/strings hook; warm, medium reverb.")),
                    ("synthwave", Json::str("85-110 BPM: wide detuned saw/low-pass pad chords, 16th/8th arp pluck, punchy gated-reverb snare on 2 & 4, tom fills, analog 8th bass, saw lead with vibrato/portamento; [i VI III VII] or [I V vi IV].")),
                    ("chiptune_sid", Json::str("120-160 BPM: pulse-wave lead/arps with PWM, triangle/saw bass, noise drums, chord arps on SID; use SID kits or add_layer type:'sid', bright thin registers, 0xy arps + 4xy vibrato and quick note OFF.")),
                    ("acid", Json::str("125-140 BPM: LOOM3 saw/square 303 line with cutoff/resonance automation, accents and tone-portamento slides, 4-on-floor kick, crisp hats, clap on 2/4, sparse minor stab; [i i i i] style drones.")),
                    ("hiphop", Json::str("80-100 BPM swung drums (groove swing 1-3 ticks), punchy kick, snare/clap on 2 & 4, soft sub bass with slides, dusty min7/maj7 keys or sample chops, sparse percussive melody; leave low-mid room for vocals.")),
                    ("electro", Json::str("125-135 BPM: syncopated kick patterns, booming 808-style bass with glides, clap/snare, robotic 16th arp, vocoder-like pad; use 2-3x 0xy arps and pitch-slide recipes.")),
                    ("drum_and_bass", Json::str("160-175 BPM: two-step kick/snare break, moving sub bass (long notes + passing tones), reese/detuned pad, fast 16th arp/lead; high-pass pad to leave sub room.")),
                    ("ambient_downtempo", Json::str("70-100 BPM: slow wide evolving pads, sparse bell/pluck motif with long reverb, soft sub pulses, lots of rests; prioritize stereo width and gentle filter curves.")),
                ]),
            ),
            (
                "steps",
                Json::Array(
                    vec![
                        "Sketch harmony first: get_scale -> write_progression (or generate_chords) with voice_leading; add bass roots.",
                        "Write/generate the lead: generate_melody or motif + develop_motif; keep strongest notes on beat rows (row % 4 == 0).",
                        "Add rhythm: generate_drums/grid or write_track euclidean; fill last bar lightly; swing accents/ghosts.",
                        "Design sounds by role: list_presets tags/role, add_layer/edit_layer, analyze_timbre, then apply_motion_recipe (arps/vibrato/slides/filter/PWM curves).",
                        "Analyze: critique_melody on lead, analyze_composition, analyze_masking/clipping, analyze_mix; fix highest severity; export.",
                    ]
                    .into_iter()
                    .map(Json::str)
                    .collect(),
                ),
            ),
        ]);
        Json::obj(vec![
            (
                "purpose",
                Json::str("Iterative composition workflow for LoomTrak AI Assist and MCP agents"),
            ),
            ("workflow", Json::Array(workflow)),
            (
                "rules",
                Json::Array(rules.into_iter().map(Json::str).collect()),
            ),
            ("mix_targets", mix_targets),
            ("composition_playbook", composition_playbook),
            (
                "current_state",
                Json::obj(vec![
                    ("name", Json::str(&m.name)),
                    ("bpm", Json::int(m.bpm as i64)),
                    ("speed", Json::int(m.speed as i64)),
                    ("channels", Json::int(ch_count as i64)),
                    ("patterns", Json::int(m.patterns.len() as i64)),
                    ("orders", Json::int(m.orders.len() as i64)),
                    ("notes", Json::int(note_cells as i64)),
                    (
                        "active_channels",
                        Json::Array(active_channels.into_iter().map(Json::int).collect()),
                    ),
                    ("used_instruments", Json::int(used_instruments as i64)),
                    ("sample_layers", Json::int(total_layers as i64)),
                    ("stereo_layers", Json::int(stereo_layers as i64)),
                    ("master_fx_enabled", Json::Bool(m.master_fx.enabled)),
                    ("limiter_enabled", Json::Bool(self.limiter_enabled)),
                    ("scale", Json::str(m.scale_name())),
                    ("scale_lock", Json::Bool(m.scale_lock)),
                ]),
            ),
            ("suggested_next", Json::Array(suggested)),
        ])
    }
}

#[cfg(test)]
mod tests {
    use crate::agent_api::AgentSession;
    use crate::json::Json;

    fn parse(s: &str) -> Json {
        Json::parse(s).unwrap()
    }

    #[test]
    fn agent_guide_lists_composition_tools_and_rules() {
        let mut s = AgentSession::from_new_song(4);
        s.call_tool(
            "set_instrument_synth",
            &parse(r#"{"slot":1,"preset":"Saw Bass"}"#),
        )
        .unwrap();
        s.call_tool(
            "write_track",
            &parse(r#"{"pattern":0,"events":[{"row":0,"ch":0,"note":"C-2","ins":1,"vol":40}]}"#),
        )
        .unwrap();
        let guide = s.call_tool("get_agent_guide", &Json::obj(vec![])).unwrap();
        let text = guide.to_json_string();
        assert!(text.contains("analyze_composition"));
        assert!(text.contains("write_track"));
        let suggested = guide
            .get("suggested_next")
            .and_then(Json::as_array)
            .unwrap()
            .iter()
            .any(|v| v.as_str().unwrap_or("").contains("analyze_composition"));
        assert!(suggested);
    }
}
