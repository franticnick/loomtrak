//! Music-level composition primitives for MCP / AI agents:
//! - enriched Sound Lab preset metadata (`preset_meta` for `list_presets`)
//! - drum-kit layout mapping (`create_grid_kit`, `get_grid`)
//! - deterministic drum pattern generation (`generate_drums`)
//! - starter song templates (`create_starter`)

use std::collections::BTreeMap;

use crate::agent_api::{instrument_hex_label, parse_root_pc, AgentSession};
use crate::drumsynth::{DrumVoice, KITS, VOICE_COUNT};
use crate::grid::{self, AcidGate, GridStepData, GRID_STEPS};
use crate::json::Json;
use crate::model::{
    note_to_string, Instrument, Module, Pattern, FX_EXTENDED, JAM_ROOT_NAMES, JAM_SCALES,
    MAX_CHANNELS, NOTE_OFF,
};
use crate::synth::{self, generate_sound, preset_count, preset_info, preset_params, SoundModel};

// ---------------------------------------------------------------------------
// Preset metadata
// ---------------------------------------------------------------------------

pub(crate) struct PresetMeta {
    pub name: String,
    pub model: String,
    pub role: &'static str,
    pub tags: Vec<String>,
    pub looped: bool,
    pub needs_off: bool,
    pub register: &'static str,
    pub character: String,
    pub description: String,
}

fn synth_role(lower: &str) -> &'static str {
    if lower.contains("bass") || lower.contains("sub") || lower.contains("deep") {
        "bass"
    } else if lower.contains("pad") || lower.contains("string") {
        "pad"
    } else if lower.contains("pluck") {
        "pluck"
    } else if lower.contains("lead") || lower.contains("brass") || lower.contains("chip") {
        "lead"
    } else if lower.contains("bell") || lower.contains("organ") || lower.contains("glass") {
        "keys"
    } else {
        "synth"
    }
}

fn role_register(role: &str, model: SoundModel) -> &'static str {
    match model {
        SoundModel::Drum | SoundModel::Fx => "C-4 trigger",
        _ => match role {
            "bass" => "low (C1-C3)",
            "pad" => "mid-wide (C3-C5)",
            "lead" | "pluck" | "arp" | "keys" => "mid-high (C4-C6)",
            "drum" | "perc" | "kick" | "snare" | "clap" | "hat" | "tom" | "cymbal" => "C-4 trigger",
            _ => "mid (C3-C5)",
        },
    }
}

pub(crate) fn preset_meta(index: usize) -> PresetMeta {
    let info = preset_info(index);
    let params = preset_params(index);
    let name = info.name.to_string();
    let lower = name.to_ascii_lowercase();
    let model = format!("{:?}", info.model);
    match info.model {
        SoundModel::Synth => {
            let role = synth_role(&lower);
            let looped = params.looped;
            let needs_off = looped;
            let wave = synth::waveform_name(params.waveform as i32).to_ascii_lowercase();
            let timbre = if params.brightness >= 11 {
                "bright"
            } else if params.brightness >= 6 {
                "warm"
            } else {
                "soft"
            };
            let mut tags = vec![
                role.to_string(),
                "synth".into(),
                "analog".into(),
                wave.clone(),
                timbre.into(),
                if looped { "sustained" } else { "one-shot" }.into(),
            ];
            if params.sub_mix > 0 {
                tags.push("sub".into());
            }
            if params.pitch_start != params.pitch_end {
                tags.push("pitch-sweep".into());
            }
            if params.attack_ms >= 20 {
                tags.push("slow-attack".into());
            }
            let mut character = format!(
                "{timbre} {wave} {role}, {}",
                if looped {
                    "sustained (needs OFF)"
                } else {
                    "one-shot"
                }
            );
            if params.sub_mix > 0 {
                character.push_str(", with sub oscillator");
            }
            if params.attack_ms >= 20 {
                character.push_str(&format!(", slow attack {}ms", params.attack_ms));
            } else if !looped {
                character.push_str(&format!(", ~{}ms tail", params.synth_length_ms));
            }
            let register = role_register(role, info.model);
            let description = format!(
                "{character}; {register}; {}",
                if looped {
                    "close with OFF or write_track length/auto_off"
                } else {
                    "plays through once"
                }
            );
            PresetMeta {
                name,
                model,
                role,
                tags,
                looped,
                needs_off,
                register,
                character,
                description,
            }
        }
        SoundModel::Drum => {
            let role = if lower.contains("kick") {
                "kick"
            } else if lower.contains("snare") {
                "snare"
            } else if lower.contains("clap") {
                "clap"
            } else if lower.contains("hat") {
                "hat"
            } else if lower.contains("tom") {
                "tom"
            } else if lower.contains("cymbal") || lower.contains("ride") || lower.contains("crash")
            {
                "cymbal"
            } else if lower.contains("rim") || lower.contains("clave") || lower.contains("cowbell")
            {
                "perc"
            } else {
                "drum"
            };
            let mut tags = vec![
                "drum".to_string(),
                role.into(),
                "one-shot".into(),
                "percussion".into(),
                "trigger:C-4".into(),
            ];
            if lower.contains("deep") {
                tags.push("low".into());
            }
            if lower.contains("open") || lower.contains("ride") || lower.contains("crash") {
                tags.push("long".into());
            }
            let character = format!("one-shot {} drum hit", role);
            let description = format!("{character}; trigger at C-4 (drum kit/GRID step)");
            PresetMeta {
                name,
                model,
                role,
                tags,
                looped: false,
                needs_off: false,
                register: "C-4 trigger",
                character,
                description,
            }
        }
        SoundModel::Fx => {
            let mut tags = vec![
                "fx".to_string(),
                "one-shot".into(),
                "sweep".into(),
                "transition".into(),
            ];
            if lower.contains("riser") || lower.contains("swell") || lower.contains("siren") {
                tags.push("rising".into());
            }
            if lower.contains("down") || lower.contains("drop") {
                tags.push("falling".into());
            }
            let character = format!("one-shot FX sweep, ~{}ms", params.fx_duration_ms);
            let description = format!("{character}; trigger at C-4 (transition/impact)");
            PresetMeta {
                name,
                model,
                role: "fx",
                tags,
                looped: false,
                needs_off: false,
                register: "C-4 trigger",
                character,
                description,
            }
        }
        SoundModel::Sid => {
            let perc = lower.contains("hi-hat")
                || lower.contains("snare")
                || lower.contains("perc")
                || lower.contains("drum")
                || lower.contains("chip hit");
            let role = if perc {
                "drum"
            } else if lower.contains("bass") {
                "bass"
            } else if lower.contains("pad") || lower.contains("string") {
                "pad"
            } else if lower.contains("lead") || lower.contains("brass") || lower.contains("growl") {
                "lead"
            } else if lower.contains("arp") {
                "arp"
            } else if lower.contains("pluck")
                || lower.contains("stab")
                || lower.contains("bell")
                || lower.contains("chime")
                || lower.contains("organ")
                || lower.contains("flute")
            {
                "keys"
            } else {
                "synth"
            };
            let mut tags = vec![
                "sid".to_string(),
                "chip".into(),
                "c-64".into(),
                role.into(),
                "sustained".into(),
                "needs-off".into(),
            ];
            if params.sid.pwm_depth > 0 {
                tags.push("pwm".into());
            }
            if params.sid.filter_mode > 0 || params.sid.filter_env_amount > 0 {
                tags.push("filter".into());
            }
            if params.sid.ring_mod {
                tags.push("ring-mod".into());
            }
            if params.sid.sync {
                tags.push("sync".into());
            }
            if params.sid.legato {
                tags.push("legato".into());
            }
            let mut character = format!("SID chip {role}, sustained until OFF");
            if params.sid.pwm_depth > 0 {
                character.push_str(", PWM");
            }
            if params.sid.filter_mode > 0 || params.sid.filter_env_amount > 0 {
                character.push_str(", filtered");
            }
            let register = role_register(role, info.model);
            let description = format!(
                "{character}; {register}; write OFF/release (write_track length or auto_off)"
            );
            PresetMeta {
                name,
                model,
                role,
                tags,
                looped: false,
                needs_off: true,
                register,
                character,
                description,
            }
        }
        SoundModel::Acid => {
            let wave = if params.acid.waveform == 0 {
                "saw"
            } else {
                "square"
            };
            let tags = vec![
                "bass".to_string(),
                "acid".into(),
                "303".into(),
                "loom3".into(),
                "one-shot".into(),
                "low".into(),
            ];
            let character = format!("LOOM3 {wave} acid bass, resonant squelch, one-shot");
            let description =
                "LOOM3 acid bass, resonant one-shot; low register (C1-C3); ideal for 16th-note riffs"
                    .to_string();
            PresetMeta {
                name,
                model,
                role: "bass",
                tags,
                looped: false,
                needs_off: false,
                register: "low (C1-C3)",
                character,
                description,
            }
        }
    }
}

pub(crate) fn preset_meta_json(index: usize) -> Json {
    let meta = preset_meta(index);
    Json::obj(vec![
        ("index", Json::int(index as i64)),
        ("name", Json::str(meta.name)),
        ("model", Json::str(meta.model)),
        ("role", Json::str(meta.role)),
        (
            "tags",
            Json::Array(meta.tags.into_iter().map(Json::str).collect()),
        ),
        ("looped", Json::Bool(meta.looped)),
        ("needs_off", Json::Bool(meta.needs_off)),
        ("register", Json::str(meta.register)),
        ("character", Json::str(meta.character)),
        ("description", Json::str(meta.description)),
    ])
}

// ---------------------------------------------------------------------------
// Drum kit mapping / GRID inspection
// ---------------------------------------------------------------------------

fn drum_voice_name(v: DrumVoice) -> &'static str {
    match v {
        DrumVoice::Kick => "Kick",
        DrumVoice::Snare => "Snare",
        DrumVoice::Clap => "Clap",
        DrumVoice::ClosedHat => "Closed Hat",
        DrumVoice::OpenHat => "Open Hat",
        DrumVoice::LowTom => "Low Tom",
        DrumVoice::HighTom => "High Tom",
        DrumVoice::Rim => "Rim",
        DrumVoice::Cowbell => "Cowbell",
        DrumVoice::Cymbal => "Cymbal",
    }
}

/// Map a GRID's columns to kit voices / instruments / channels.
pub(crate) fn drum_kit_mapping(module: &Module, grid_idx: usize) -> Result<Vec<Json>, String> {
    let grid = module
        .grids
        .get(grid_idx)
        .ok_or_else(|| format!("grid {grid_idx} not found"))?;
    let mut out = Vec::with_capacity(grid.columns.len());
    for (col, &ins) in grid.columns.iter().enumerate() {
        let voice = DrumVoice::ALL.get(col).copied();
        let ch = grid.channel_for_column(col);
        let ins_name = module
            .instrument(ins)
            .map(|i| i.name.clone())
            .unwrap_or_default();
        let mut fields = vec![
            ("column", Json::int(col as i64)),
            (
                "voice",
                Json::str(voice.map(drum_voice_name).unwrap_or("Column").to_string()),
            ),
            ("instrument", Json::int(ins as i64)),
            ("instrument_name", Json::str(ins_name)),
            ("channel", Json::int(ch as i64)),
            (
                "default_note",
                Json::str(note_to_string(grid.root_note(col))),
            ),
        ];
        if let Some(v) = voice {
            fields.push(("lane", Json::int(v.lane() as i64)));
        }
        out.push(Json::obj(fields));
    }
    Ok(out)
}

pub(crate) fn get_grid_read(module: &Module, args: &Json) -> Result<Json, String> {
    let gi = args.get("grid_index").and_then(Json::as_usize).unwrap_or(0);
    if module.grids.is_empty() {
        return Err("no GRID instruments in this song; call create_grid_kit first".into());
    }
    let grid = module
        .grids
        .get(gi)
        .ok_or_else(|| format!("grid {gi} not found (song has {})", module.grids.len()))?;
    let pat_idx = args
        .get("pattern")
        .and_then(Json::as_usize)
        .unwrap_or_else(|| module.pattern_for_order(0));
    let pat = module
        .pattern_at(pat_idx)
        .ok_or_else(|| format!("pattern {pat_idx} not found"))?;
    let pages = grid::page_count(pat.rows);
    let page = args.get("page").and_then(Json::as_usize).unwrap_or(0);
    if page >= pages {
        return Err(format!(
            "page {page} out of range (pattern {pat_idx} has {pages} page(s) of {} steps)",
            GRID_STEPS
        ));
    }
    let is_acid = grid::grid_is_acid(module, grid);
    let steps = (pat.rows - page * GRID_STEPS).min(GRID_STEPS);
    let mut columns = Vec::new();
    let mut events = Vec::new();
    let mut acid_steps = Vec::new();
    for col in 0..grid.columns.len() {
        let ch = grid.channel_for_column(col);
        let ins = grid.columns[col];
        let ins_name = module
            .instrument(ins)
            .map(|i| i.name.clone())
            .unwrap_or_default();
        let mut hits = String::with_capacity(GRID_STEPS);
        if is_acid {
            for step in 0..GRID_STEPS {
                let a = if step < steps {
                    grid::read_acid_step(module, gi, pat_idx, col, page, step)
                } else {
                    Default::default()
                };
                let ch_c = match a.gate {
                    AcidGate::Hit if a.accent => 'X',
                    AcidGate::Hit => 'x',
                    AcidGate::Off => '-',
                    AcidGate::Tie => '.',
                };
                hits.push(ch_c);
                if step < steps {
                    let row = grid::step_row(page, step);
                    let gate = match a.gate {
                        AcidGate::Hit => "hit",
                        AcidGate::Tie => "tie",
                        AcidGate::Off => "off",
                    };
                    let mut f = vec![
                        ("column", Json::int(col as i64)),
                        ("ch", Json::int(ch as i64)),
                        ("step", Json::int(step as i64)),
                        ("row", Json::int(row as i64)),
                        ("gate", Json::str(gate)),
                        ("accent", Json::Bool(a.accent)),
                        ("slide", Json::Bool(a.slide)),
                    ];
                    if a.gate == AcidGate::Hit {
                        f.push(("note", Json::str(note_to_string(a.note))));
                    }
                    if let Some(c) = a.lock_cutoff {
                        f.push(("lock_cutoff", Json::int(c as i64)));
                    }
                    if let Some(r) = a.lock_res {
                        f.push(("lock_res", Json::int(r as i64)));
                    }
                    acid_steps.push(Json::obj(f));
                }
            }
            columns.push(Json::obj(vec![
                ("column", Json::int(col as i64)),
                ("ch", Json::int(ch as i64)),
                ("instrument", Json::int(ins as i64)),
                (
                    "instrument_hex",
                    Json::str(instrument_hex_label(ins as usize)),
                ),
                ("instrument_name", Json::str(ins_name.clone())),
                (
                    "default_note",
                    Json::str(note_to_string(grid.root_note(col))),
                ),
                ("hits", Json::str(hits.clone())),
            ]));
        } else {
            for step in 0..GRID_STEPS {
                let data = if step < steps {
                    grid::read_step_data(module, gi, pat_idx, col, page, step)
                } else {
                    GridStepData::default()
                };
                hits.push(if data.on { 'x' } else { '.' });
                if step < steps && (data.on || data.effect != 0 || data.param != 0) {
                    let row = grid::step_row(page, step);
                    let mut f = vec![
                        ("column", Json::int(col as i64)),
                        ("ch", Json::int(ch as i64)),
                        ("step", Json::int(step as i64)),
                        ("row", Json::int(row as i64)),
                        ("on", Json::Bool(data.on)),
                        ("level", Json::int(data.level as i64)),
                    ];
                    if data.on {
                        f.push(("note", Json::str(note_to_string(data.note))));
                        let held_ins = if data.instrument != 0 {
                            data.instrument
                        } else {
                            ins
                        };
                        f.push(("instrument", Json::int(held_ins as i64)));
                        f.push((
                            "instrument_hex",
                            Json::str(instrument_hex_label(held_ins as usize)),
                        ));
                    }
                    if data.effect != 0 || data.param != 0 {
                        f.push((
                            "fx",
                            Json::str(crate::model::effect_to_char(data.effect).to_string()),
                        ));
                        f.push(("param", Json::int(data.param as i64)));
                    }
                    events.push(Json::obj(f));
                }
            }
            columns.push(Json::obj(vec![
                ("column", Json::int(col as i64)),
                ("ch", Json::int(ch as i64)),
                ("instrument", Json::int(ins as i64)),
                (
                    "instrument_hex",
                    Json::str(instrument_hex_label(ins as usize)),
                ),
                ("instrument_name", Json::str(ins_name)),
                (
                    "default_note",
                    Json::str(note_to_string(grid.root_note(col))),
                ),
                ("hits", Json::str(hits)),
            ]));
        }
    }
    let mut fields = vec![
        ("grid_index", Json::int(gi as i64)),
        ("name", Json::str(grid.name.clone())),
        ("is_acid", Json::Bool(is_acid)),
        ("base_channel", Json::int(grid.base_channel as i64)),
        ("pattern", Json::int(pat_idx as i64)),
        ("rows", Json::int(pat.rows as i64)),
        ("page", Json::int(page as i64)),
        ("pages", Json::int(pages as i64)),
        ("steps", Json::int(steps as i64)),
        (
            "scale_root",
            Json::str(JAM_ROOT_NAMES[grid.scale_root as usize % 12]),
        ),
        (
            "scale",
            Json::str(module.scale_name_at(grid.scale as usize)),
        ),
        ("columns", Json::Array(columns)),
    ];
    if is_acid {
        fields.push(("acid_steps", Json::Array(acid_steps)));
        fields.push(("events", Json::Array(Vec::new())));
    } else {
        fields.push(("events", Json::Array(events)));
    }
    Ok(Json::obj(fields))
}

// ---------------------------------------------------------------------------
// Drum pattern generation
// ---------------------------------------------------------------------------

fn normalize_style(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .flat_map(|c| c.to_lowercase())
        .collect()
}

fn style_patterns(style: &str) -> Result<[&'static str; VOICE_COUNT], String> {
    // Order: Kick, Snare, Clap, ClosedHat, OpenHat, LowTom, HighTom, Rim, Cowbell, Cymbal.
    // Symbols: x = normal hit, X = accent, o = ghost, . or - = rest.
    match normalize_style(style).as_str() {
        "basic" | "rock" | "pop" => Ok([
            "x...x...x...x...",
            "....x.......x...",
            "",
            "x.x.x.x.x.x.x.x.",
            "",
            "",
            "",
            "",
            "",
            "",
        ]),
        "house" => Ok([
            "x...x...x...x...",
            "",
            "....x.......x...",
            "..x...x...x...x.",
            "",
            "",
            "",
            "",
            "",
            "",
        ]),
        "techno" => Ok([
            "x...x...x...x...",
            "",
            "....x.......x...",
            "X.x.X.x.X.x.X.x.",
            "",
            "",
            "",
            "",
            "",
            "",
        ]),
        "acid" => Ok([
            "x...x...x...x...",
            "",
            "....x.......x...",
            "..x...x...x...x.",
            "",
            "",
            "",
            "",
            "",
            "",
        ]),
        "synthwave" | "80s" => Ok([
            "x...x...x...x...",
            "....x.......x...",
            "",
            "x.x.x.x.x.x.x.x.",
            "",
            "",
            "",
            "",
            "",
            "",
        ]),
        "dnb" | "drumnbass" | "drumandbass" | "drumbass" | "jungle" => Ok([
            "x.........x.....",
            "....X.......X...",
            "",
            "x.x.x.x.x.x.x.x.",
            "..............x.",
            "",
            "",
            "",
            "",
            "",
        ]),
        "hiphop" | "boombap" | "lofi" | "hip-hop" => Ok([
            "x.....x...x.....",
            "....x.......x...",
            "",
            "x.x.x.x.x.x.x.x.",
            "",
            "",
            "",
            "",
            "",
            "",
        ]),
        "electro" => Ok([
            "x...x...x...x...",
            "....x.......x...",
            "",
            "..x...x...x...x.",
            "..............x.",
            "",
            "",
            "",
            "",
            "",
        ]),
        other => Err(format!(
            "unknown drum style '{other}' (use basic|house|techno|acid|synthwave|dnb|hiphop|electro)"
        )),
    }
}

fn parse_step_pattern(s: &str) -> Result<Vec<Option<u8>>, String> {
    if s.is_empty() {
        return Ok(vec![None; GRID_STEPS]);
    }
    let chars: Vec<char> = s.chars().collect();
    if chars.len() != GRID_STEPS {
        return Err(format!(
            "drum step pattern '{s}' must be exactly {GRID_STEPS} characters (got {})",
            chars.len()
        ));
    }
    let mut out = Vec::with_capacity(GRID_STEPS);
    for c in chars {
        let level = match c {
            '.' | '-' | ' ' => None,
            'X' => Some(8),
            'x' => Some(6),
            'o' | 'g' => Some(3),
            '1'..='8' => Some(c as u8 - b'0'),
            other => {
                return Err(format!(
                    "invalid drum step symbol '{other}' (use x, X, o/g, 1..8, or . / -)"
                ))
            }
        };
        out.push(level);
    }
    Ok(out)
}

fn voice_from_key(key: &str) -> Option<usize> {
    let k = normalize_style(key);
    match k.as_str() {
        "kick" | "bd" | "bassdrum" | "0" => Some(0),
        "snare" | "sd" | "1" => Some(1),
        "clap" | "cp" | "2" => Some(2),
        "closedhat" | "clhat" | "hat" | "hihat" | "ch" | "3" => Some(3),
        "openhat" | "ophat" | "oh" | "4" => Some(4),
        "lowtom" | "lotom" | "lt" | "5" => Some(5),
        "hightom" | "hitom" | "ht" | "6" => Some(6),
        "rim" | "rimshot" | "7" => Some(7),
        "cowbell" | "cb" | "8" => Some(8),
        "cymbal" | "crash" | "ride" | "9" => Some(9),
        _ => None,
    }
}

/// Map each GRID column to a DrumVoice index (prefers instrument names, falls
/// back to kit column order for columns 0..VOICE_COUNT).
fn grid_voice_columns(module: &Module, grid_idx: usize) -> Vec<(usize, usize)> {
    let Some(grid) = module.grids.get(grid_idx) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for (col, &ins) in grid.columns.iter().enumerate() {
        let name = module
            .instrument(ins)
            .map(|i| i.name.to_ascii_lowercase())
            .unwrap_or_default();
        let sname = module
            .instrument(ins)
            .and_then(|i| i.samples.first())
            .map(|s| s.name.to_ascii_lowercase())
            .unwrap_or_default();
        let mut voice = None;
        for text in [name.as_str(), sname.as_str()] {
            if text.contains("closed") && text.contains("hat") {
                voice = Some(DrumVoice::ClosedHat as usize);
            } else if text.contains("open") && text.contains("hat") {
                voice = Some(DrumVoice::OpenHat as usize);
            } else if text.contains("hi-hat") || text.contains("hihat") || text.contains("hat") {
                voice = Some(DrumVoice::ClosedHat as usize);
            } else if text.contains("snare") {
                voice = Some(DrumVoice::Snare as usize);
            } else if text.contains("clap") {
                voice = Some(DrumVoice::Clap as usize);
            } else if text.contains("kick") {
                voice = Some(DrumVoice::Kick as usize);
            } else if text.contains("low tom") || text.contains("lowtom") {
                voice = Some(DrumVoice::LowTom as usize);
            } else if text.contains("high tom") || text.contains("hightom") || text.contains("tom")
            {
                voice = Some(DrumVoice::HighTom as usize);
            } else if text.contains("rim") || text.contains("clave") {
                voice = Some(DrumVoice::Rim as usize);
            } else if text.contains("cowbell") {
                voice = Some(DrumVoice::Cowbell as usize);
            } else if text.contains("cymbal") || text.contains("crash") || text.contains("ride") {
                voice = Some(DrumVoice::Cymbal as usize);
            }
            if voice.is_some() {
                break;
            }
        }
        let voice = voice.unwrap_or(col.min(VOICE_COUNT - 1));
        out.push((col, voice));
    }
    out
}

struct DrumOpts<'a> {
    style: &'a str,
    bars: usize,
    start_page: usize,
    clear: bool,
    fill_last_bar: bool,
    swing: u8,
    overrides: BTreeMap<usize, Vec<Option<u8>>>,
}

fn generate_drums_into(
    module: &mut Module,
    grid_idx: usize,
    pat_idx: usize,
    opts: &DrumOpts<'_>,
) -> Result<usize, String> {
    let grid = module
        .grids
        .get(grid_idx)
        .ok_or_else(|| format!("grid {grid_idx} not found"))?
        .clone();
    if grid::grid_is_acid(module, &grid) {
        return Err(format!(
            "GRID '{}' is a LOOM3 ACID grid; use generate_acid_line or get_grid instead",
            grid.name
        ));
    }
    let pat = module
        .pattern_at(pat_idx)
        .ok_or_else(|| format!("pattern {pat_idx} not found"))?;
    let pages = grid::page_count(pat.rows);
    if opts.bars == 0 || opts.start_page + opts.bars > pages {
        return Err(format!(
            "bars {} from page {} exceeds pattern {pat_idx} ({} row(s), {} page(s) of 16 steps)",
            opts.bars, opts.start_page, pat.rows, pages
        ));
    }
    let patterns = style_patterns(opts.style)?;
    let mut per_voice: Vec<Vec<Option<u8>>> = Vec::with_capacity(VOICE_COUNT);
    for voice in 0..VOICE_COUNT {
        if let Some(ov) = opts.overrides.get(&voice) {
            per_voice.push(ov.clone());
        } else {
            per_voice.push(parse_step_pattern(patterns[voice])?);
        }
    }
    let cols = grid_voice_columns(module, grid_idx);
    if cols.is_empty() {
        return Err(format!("GRID '{}' has no columns", grid.name));
    }
    let channels = module.channels;
    let mut writes: Vec<(usize, usize, usize, GridStepData)> = Vec::new();
    for bar in 0..opts.bars {
        let page = opts.start_page + bar;
        for &(col, voice) in &cols {
            let ch = grid.channel_for_column(col);
            if ch >= channels {
                continue;
            }
            let pat_steps = &per_voice[voice];
            for step in 0..GRID_STEPS {
                if let Some(level) = pat_steps[step] {
                    let row = page * GRID_STEPS + step;
                    if row >= pat.rows {
                        continue;
                    }
                    let (effect, param) = if opts.swing > 0 && step % 2 == 1 {
                        (FX_EXTENDED, 0xD0 | (opts.swing & 0x0F))
                    } else {
                        (0, 0)
                    };
                    writes.push((
                        col,
                        page,
                        step,
                        GridStepData {
                            on: true,
                            note: grid.root_note(col),
                            level,
                            instrument: 0,
                            effect,
                            param,
                        },
                    ));
                }
            }
        }
    }
    if opts.fill_last_bar && opts.bars > 0 {
        let page = opts.start_page + opts.bars - 1;
        let find_col = |voice: usize| cols.iter().find(|&&(_, v)| v == voice).map(|&(c, _)| c);
        if let Some(col) = find_col(DrumVoice::Snare as usize) {
            for (step, level) in [(12, 6u8), (13, 6), (14, 7), (15, 8)] {
                let row = page * GRID_STEPS + step;
                if row < pat.rows {
                    writes.push((
                        col,
                        page,
                        step,
                        GridStepData {
                            on: true,
                            note: grid.root_note(col),
                            level,
                            instrument: 0,
                            effect: 0,
                            param: 0,
                        },
                    ));
                }
            }
        }
        if let Some(col) = find_col(DrumVoice::LowTom as usize) {
            let step = 14;
            let row = page * GRID_STEPS + step;
            if row < pat.rows {
                writes.push((
                    col,
                    page,
                    step,
                    GridStepData {
                        on: true,
                        note: grid.root_note(col),
                        level: 7,
                        instrument: 0,
                        effect: 0,
                        param: 0,
                    },
                ));
            }
        }
        if let Some(col) = find_col(DrumVoice::HighTom as usize) {
            let step = 15;
            let row = page * GRID_STEPS + step;
            if row < pat.rows {
                writes.push((
                    col,
                    page,
                    step,
                    GridStepData {
                        on: true,
                        note: grid.root_note(col),
                        level: 8,
                        instrument: 0,
                        effect: 0,
                        param: 0,
                    },
                ));
            }
        }
    }

    if opts.clear {
        for page in opts.start_page..opts.start_page + opts.bars {
            for &(col, _) in &cols {
                for step in 0..GRID_STEPS {
                    grid::clear_step(module, grid_idx, pat_idx, col, page, step);
                }
            }
        }
    }
    let mut written = 0usize;
    for (col, page, step, data) in writes {
        if grid::write_step_data(module, grid_idx, pat_idx, col, page, step, data) {
            written += 1;
        }
    }
    module.modified = true;
    Ok(written)
}

impl AgentSession {
    pub(crate) fn get_grid(&self, args: &Json) -> Result<Json, String> {
        get_grid_read(&self.module, args)
    }

    pub(crate) fn generate_drums(&mut self, args: &Json) -> Result<Json, String> {
        let gi = match args.get("grid_index").and_then(Json::as_usize) {
            Some(gi) => gi,
            None => self
                .module
                .grids
                .iter()
                .enumerate()
                .find(|(idx, g)| {
                    !grid::grid_is_acid(&self.module, g)
                        && !grid_voice_columns(&self.module, *idx).is_empty()
                })
                .map(|(idx, _)| idx)
                .ok_or("no drum GRID found; call create_grid_kit first (or pass grid_index)")?,
        };
        let grid = self
            .module
            .grids
            .get(gi)
            .ok_or_else(|| format!("grid {gi} not found (song has {})", self.module.grids.len()))?
            .clone();
        if grid::grid_is_acid(&self.module, &grid) {
            return Err(format!(
                "GRID '{}' is a LOOM3 ACID grid; use generate_acid_line instead",
                grid.name
            ));
        }
        let pat_idx = args
            .get("pattern")
            .and_then(Json::as_usize)
            .unwrap_or_else(|| self.module.pattern_for_order(0));
        let pat = self
            .module
            .pattern_at(pat_idx)
            .ok_or_else(|| format!("pattern {pat_idx} not found"))?;
        let pages = grid::page_count(pat.rows);
        let style = args.get("style").and_then(Json::as_str).unwrap_or("basic");
        // Validate style eagerly even when every voice is overridden.
        let _ = style_patterns(style)?;
        let bars = args.get("bars").and_then(Json::as_usize).unwrap_or(pages);
        let start_page = args.get("start_page").and_then(Json::as_usize).unwrap_or(0);
        if bars == 0 || start_page + bars > pages {
            return Err(format!(
                "bars {bars} from page {start_page} exceeds pattern {pat_idx} ({} row(s), {pages} page(s) of 16 steps)",
                pat.rows
            ));
        }
        let clear = args.get("clear").and_then(Json::as_bool).unwrap_or(true);
        let fill_last_bar = args
            .get("fill_last_bar")
            .and_then(Json::as_bool)
            .unwrap_or(false);
        let swing = args
            .get("swing")
            .or_else(|| args.get("swing_ticks"))
            .and_then(Json::as_u64)
            .unwrap_or(0)
            .min(15) as u8;
        let mut overrides: BTreeMap<usize, Vec<Option<u8>>> = BTreeMap::new();
        if let Some(steps_val) = args.get("steps") {
            let obj = steps_val
                .as_object()
                .ok_or("'steps' must be an object mapping voice names to 16-char patterns")?;
            for (key, val) in obj {
                let voice = voice_from_key(key).ok_or_else(|| {
                    format!(
                        "unknown drum voice '{key}' (use kick, snare, clap, closed_hat, open_hat, low_tom, high_tom, rim, cowbell, cymbal)"
                    )
                })?;
                let s = val
                    .as_str()
                    .ok_or_else(|| format!("steps.{key} must be a string pattern"))?;
                overrides.insert(voice, parse_step_pattern(s)?);
            }
        }
        let opts = DrumOpts {
            style,
            bars,
            start_page,
            clear,
            fill_last_bar,
            swing,
            overrides,
        };
        let before = self.module.clone();
        let mut work = before.clone();
        let written = generate_drums_into(&mut work, gi, pat_idx, &opts)?;
        let changed = work.patterns != before.patterns;
        if changed {
            self.push_undo_snapshot("AI: generate drums", before);
            self.module = work;
            self.module.modified = true;
        }
        Ok(Json::obj(vec![
            ("grid_index", Json::int(gi as i64)),
            ("grid_name", Json::str(grid.name.clone())),
            ("pattern", Json::int(pat_idx as i64)),
            ("style", Json::str(normalize_style(style))),
            ("bars", Json::int(bars as i64)),
            ("start_page", Json::int(start_page as i64)),
            ("swing", Json::int(swing as i64)),
            ("fill_last_bar", Json::Bool(fill_last_bar)),
            ("cleared", Json::Bool(clear)),
            ("steps_written", Json::int(written as i64)),
            ("changed", Json::Bool(changed)),
            ("voices", Json::Array(drum_kit_mapping(&self.module, gi)?)),
        ]))
    }

    // -----------------------------------------------------------------------
    // Starter song templates
    // -----------------------------------------------------------------------

    pub(crate) fn create_starter(&mut self, args: &Json) -> Result<Json, String> {
        let raw_style = args.get("style").and_then(Json::as_str).unwrap_or("techno");
        let style_key = normalize_style(raw_style);
        let def = starter_def(&style_key)
            .ok_or_else(|| format!(
                "unknown starter style '{raw_style}' (use techno|house|acid|synthwave|chiptune|dnb|hiphop|electro)"
            ))?;
        let key_str = args
            .get("key")
            .or_else(|| args.get("scale_root"))
            .or_else(|| args.get("root"))
            .and_then(Json::as_str)
            .unwrap_or("C");
        let root_pc =
            parse_root_pc(key_str).ok_or_else(|| format!("unknown key/root '{key_str}'"))?;
        let scale_name = args
            .get("scale")
            .and_then(Json::as_str)
            .unwrap_or(def.scale);
        let scale_idx = JAM_SCALES
            .iter()
            .position(|(n, _)| n.eq_ignore_ascii_case(scale_name))
            .ok_or_else(|| {
                format!(
                    "unknown scale '{scale_name}' (use a built-in name such as MINOR, MAJOR, DORIAN, PHRYGIAN)"
                )
            })?;
        let bpm = args
            .get("bpm")
            .and_then(Json::as_u64)
            .map(|b| b.clamp(32, 255) as u16)
            .unwrap_or(def.bpm);
        let bars = args
            .get("bars")
            .and_then(Json::as_usize)
            .unwrap_or(4)
            .clamp(2, 16);
        let channels = args.get("channels").and_then(Json::as_usize).unwrap_or(16);
        if !(15..=MAX_CHANNELS).contains(&channels) {
            return Err(format!(
                "starter needs 15..={MAX_CHANNELS} channels (10 drum-kit channels + bass + 3 chord channels + lead), got {channels}"
            ));
        }
        let seed = args.get("seed").and_then(Json::as_u64).unwrap_or(1);
        let name: String = args
            .get("name")
            .and_then(Json::as_str)
            .map(|s| s.to_string())
            .unwrap_or_else(|| format!("Starter {}", def.label));
        let name: String = name.chars().take(20).collect();

        // Validate presets exist before building.
        for preset in [def.bass_preset, def.pad_preset, def.lead_preset] {
            if !(0..preset_count()).any(|i| preset_info(i).name.eq_ignore_ascii_case(preset)) {
                return Err(format!("starter preset '{preset}' not found in this build"));
            }
        }
        let rows = bars * 16;
        let kit_idx = def.kit;
        let mut m = Module::new(channels);
        m.name = name.clone();
        m.bpm = bpm;
        m.speed = 6;
        m.set_song_scale(root_pc, scale_idx, true);
        m.patterns = vec![Pattern::new(rows, channels), Pattern::new(rows, channels)];
        m.orders = vec![0, 0, 1, 0];
        m.restart_pos = 0;

        // Drum kit occupies channels 0..10 and instrument slots 1..10.
        let gi = grid::create_from_kit(&mut m, kit_idx, Some(0))?;
        let drum_opts = DrumOpts {
            style: def.drum_style,
            bars,
            start_page: 0,
            clear: true,
            fill_last_bar: false,
            swing: def.swing,
            overrides: BTreeMap::new(),
        };
        generate_drums_into(&mut m, gi, 0, &drum_opts)?;
        let drum_opts_fill = DrumOpts {
            style: def.drum_style,
            bars,
            start_page: 0,
            clear: true,
            fill_last_bar: true,
            swing: def.swing,
            overrides: BTreeMap::new(),
        };
        generate_drums_into(&mut m, gi, 1, &drum_opts_fill)?;

        // Melodic instruments: slots 11 (bass), 12 (pad), 13 (lead).
        let bass_ins = 11u8;
        let pad_ins = 12u8;
        let lead_ins = 13u8;
        let bass_ch = 10usize;
        let chord_chs = [11usize, 12, 13];
        let lead_ch = 14usize;
        m.instruments[bass_ins as usize - 1] =
            make_preset_instrument(def.bass_preset, &format!("Bass ({})", def.bass_preset))?;
        m.instruments[pad_ins as usize - 1] =
            make_preset_instrument(def.pad_preset, &format!("Pad ({})", def.pad_preset))?;
        m.instruments[lead_ins as usize - 1] =
            make_preset_instrument(def.lead_preset, &format!("Lead ({})", def.lead_preset))?;

        let intervals: &'static [i32] = JAM_SCALES[scale_idx].1;
        for pat_idx in 0..2 {
            let pattern_variant = pat_idx == 1;
            let lead_offsets = if pattern_variant && (seed % 2 == 1) {
                &def.lead_offsets_b
            } else {
                &def.lead_offsets_a
            };

            // Pad/chord triads, bass and lead per bar.
            let mut bass_events: Vec<(usize, u8, u8, usize)> = Vec::new();
            let mut chord_events: [Vec<(usize, u8, u8, usize)>; 3] =
                [Vec::new(), Vec::new(), Vec::new()];
            let mut lead_events: Vec<(usize, u8, u8, usize)> = Vec::new();
            for bar in 0..bars {
                let deg = def.progression[bar % def.progression.len()] as i32;
                let bar_row = bar * 16;
                // Chord triad.
                for (i, off) in [0i32, 2, 4].into_iter().enumerate() {
                    let note = scale_degree_note(root_pc, intervals, deg + off, def.chord_octave);
                    chord_events[i].push((bar_row, note, def.pad_vol, 16));
                }
                // Bass phrase.
                for &(step, off, len) in def.bass_pattern {
                    let row = bar_row + step;
                    if row >= rows {
                        continue;
                    }
                    let note = scale_degree_note(root_pc, intervals, deg + off, def.bass_octave);
                    bass_events.push((row, note, def.bass_vol, len));
                }
                // Lead / arp phrase on 8th steps.
                for (i, &step) in [0usize, 2, 4, 6, 8, 10, 12, 14].iter().enumerate() {
                    let row = bar_row + step;
                    if row >= rows {
                        continue;
                    }
                    let note = scale_degree_note(
                        root_pc,
                        intervals,
                        deg + lead_offsets[i],
                        def.lead_octave,
                    );
                    lead_events.push((row, note, def.lead_vol, 2));
                }
            }
            {
                let pat = &mut m.patterns[pat_idx];
                write_note_line(pat, channels, bass_ch, bass_ins, &bass_events);
                for (i, ch) in chord_chs.into_iter().enumerate() {
                    write_note_line(pat, channels, ch, pad_ins, &chord_events[i]);
                }
                write_note_line(pat, channels, lead_ch, lead_ins, &lead_events);
            }
        }

        // Balanced starter mix + light reverb/delay sends.
        {
            let vols = [
                100u8, 100, 100, 86, 84, 88, 88, 86, 84, 82,  // kit channels 0..9
                104, // bass
                70, 70, 70, // chords
                78, // lead
            ];
            let pans = [
                128u8, 128, 128, 142, 110, 104, 152, 154, 112, 164, // kit
                128, // bass
                112, 128, 144, // chords
                134, // lead
            ];
            for ch in 0..15 {
                m.mixer.channel_volume[ch] = vols[ch];
                m.mixer.channel_pan[ch] = pans[ch];
                m.mixer.channel_width[ch] = 100;
                m.mixer.mute[ch] = false;
                m.mixer.solo[ch] = false;
            }
            m.mixer.master_volume = 100;
            m.mixer.limiter_enabled = true;
            // sends: kit ambience on clap/snare/percussion, reverb on pad/lead, delay on lead.
            let send_b = [
                0u8, 8, 12, 0, 4, 6, 6, 8, 6, 8, // kit
                0, // bass
                22, 22, 22, // chords
                16, // lead
            ];
            let send_a = [
                0u8, 0, 0, 0, 0, 0, 0, 0, 0, 0, // kit
                0, // bass
                4, 4, 4,  // chords
                12, // lead
            ];
            for ch in 0..15 {
                m.channel_send_b[ch] = send_b[ch];
                m.channel_send_a[ch] = send_a[ch];
            }
        }
        m.modified = true;

        let kit_mapping = drum_kit_mapping(&m, gi)?;
        let instruments_json = Json::obj(vec![
            (
                "bass",
                Json::obj(vec![
                    ("channel", Json::int(bass_ch as i64)),
                    ("instrument", Json::int(bass_ins as i64)),
                    ("preset", Json::str(def.bass_preset)),
                ]),
            ),
            (
                "chords",
                Json::obj(vec![
                    (
                        "channels",
                        Json::Array(vec![Json::int(11), Json::int(12), Json::int(13)]),
                    ),
                    ("instrument", Json::int(pad_ins as i64)),
                    ("preset", Json::str(def.pad_preset)),
                ]),
            ),
            (
                "lead",
                Json::obj(vec![
                    ("channel", Json::int(lead_ch as i64)),
                    ("instrument", Json::int(lead_ins as i64)),
                    ("preset", Json::str(def.lead_preset)),
                ]),
            ),
        ]);
        let chord_roots: Vec<Json> = (0..bars)
            .map(|bar| {
                let deg = def.progression[bar % def.progression.len()] as i32;
                let note = scale_degree_note(root_pc, intervals, deg, def.chord_octave);
                Json::str(note_to_string(note))
            })
            .collect();

        self.push_undo("AI: create starter");
        self.module = m;
        self.sync_mix_from_module();
        Ok(Json::obj(vec![
            ("name", Json::str(name)),
            ("style", Json::str(style_key)),
            ("label", Json::str(def.label)),
            ("bpm", Json::int(bpm as i64)),
            ("speed", Json::int(6)),
            (
                "key",
                Json::str(JAM_ROOT_NAMES[root_pc as usize]),
            ),
            ("scale", Json::str(JAM_SCALES[scale_idx].0)),
            ("scale_lock", Json::Bool(true)),
            ("channels", Json::int(channels as i64)),
            ("patterns", Json::int(2)),
            ("pattern_rows", Json::int(rows as i64)),
            ("bars_per_pattern", Json::int(bars as i64)),
            (
                "orders",
                Json::Array(vec![Json::int(0), Json::int(0), Json::int(1), Json::int(0)]),
            ),
            ("kit_index", Json::int(kit_idx as i64)),
            ("kit", Json::str(KITS[kit_idx].name)),
            ("kit_blurb", Json::str(KITS[kit_idx].blurb)),
            ("grid_index", Json::int(gi as i64)),
            ("drums", Json::Array(kit_mapping)),
            ("instruments", instruments_json),
            (
                "progression_degrees",
                Json::Array(
                    def.progression
                        .iter()
                        .map(|&d| Json::int(d as i64))
                        .collect(),
                ),
            ),
            ("chord_bars", Json::Array(chord_roots)),
            (
                "suggested_next",
                Json::Array(vec![
                    Json::str("Run analyze_composition (alias critique_song) to check the scorecard, then refine parts or arrangement."),
                    Json::str("Run analyze_mix for loudness/spectral balance; tweak with set_mixer/set_routing."),
                    Json::str("In --live mode use transport play_song; export with export_wav or save_song."),
                ]),
            ),
        ]))
    }
}

fn make_preset_instrument(preset_name: &str, name: &str) -> Result<Instrument, String> {
    let pi = (0..preset_count())
        .find(|&i| preset_info(i).name.eq_ignore_ascii_case(preset_name))
        .ok_or_else(|| format!("unknown synth preset '{preset_name}'"))?;
    let params = preset_params(pi);
    let info = preset_info(pi);
    let mut smp = generate_sound(&params, info.name);
    smp.generator = Some(Box::new(params));
    let mut ins = Instrument::default();
    ins.name = name.chars().take(22).collect();
    ins.sample_map = [0; 96];
    ins.samples.push(smp);
    Ok(ins)
}

fn scale_degree_note(root_pc: u8, intervals: &[i32], degree: i32, octave: i32) -> u8 {
    let n = intervals.len().max(1) as i32;
    let oct = degree.div_euclid(n);
    let idx = degree.rem_euclid(n) as usize;
    let semis = root_pc as i32 + intervals[idx] + 12 * (octave + oct);
    (semis + 1).clamp(1, 96) as u8
}

/// Write a monophonic note line on one channel. Notes are written first, then
/// OFF cells are placed after each note's length only when no later note
/// retriggers the channel (so looped/SID patches never bleed at pattern end).
fn write_note_line(
    pat: &mut Pattern,
    channels: usize,
    ch: usize,
    ins: u8,
    events: &[(usize, u8, u8, usize)],
) {
    let mut by_row: BTreeMap<usize, (u8, u8, usize)> = BTreeMap::new();
    for &(row, note, vol, len) in events {
        if row < pat.rows && (1..=96).contains(&note) {
            by_row.insert(row, (note, vol.min(64), len));
        }
    }
    let rows: Vec<usize> = by_row.keys().copied().collect();
    for &row in &rows {
        let (note, vol, _) = by_row[&row];
        if let Some(cell) = pat.get_mut(row, ch, channels) {
            cell.note = note;
            cell.instrument = ins;
            cell.volume = 0x10 + vol;
        }
    }
    for (idx, &row) in rows.iter().enumerate() {
        let (_, _, len) = by_row[&row];
        let next_row = rows.get(idx + 1).copied();
        let mut off_row = row.saturating_add(len);
        if off_row >= pat.rows {
            off_row = pat.rows.saturating_sub(1);
        }
        if off_row <= row {
            continue;
        }
        if let Some(next) = next_row {
            if next <= off_row {
                // A later note retriggers before the OFF; no OFF needed.
                continue;
            }
        }
        if by_row.contains_key(&off_row) {
            continue;
        }
        if pat.get(off_row, ch, channels).note == 0 {
            if let Some(cell) = pat.get_mut(off_row, ch, channels) {
                cell.note = NOTE_OFF;
            }
        }
    }
}

struct StarterDef {
    label: &'static str,
    bpm: u16,
    scale: &'static str,
    kit: usize,
    drum_style: &'static str,
    swing: u8,
    bass_preset: &'static str,
    pad_preset: &'static str,
    lead_preset: &'static str,
    progression: &'static [usize],
    bass_pattern: &'static [(usize, i32, usize)],
    bass_octave: i32,
    chord_octave: i32,
    lead_octave: i32,
    bass_vol: u8,
    pad_vol: u8,
    lead_vol: u8,
    lead_offsets_a: [i32; 8],
    lead_offsets_b: [i32; 8],
}

fn starter_def(style: &str) -> Option<StarterDef> {
    let d = match style {
        "techno" => StarterDef {
            label: "Techno",
            bpm: 128,
            scale: "MINOR",
            kit: 1, // PUNCH
            drum_style: "techno",
            swing: 0,
            bass_preset: "Saw Bass",
            pad_preset: "Warm Pad",
            lead_preset: "Pluck Square",
            progression: &[0, 0, 5, 6],
            bass_pattern: &[
                (0, 0, 1),
                (2, 0, 1),
                (4, 0, 1),
                (6, 4, 1),
                (8, 0, 1),
                (10, 0, 1),
                (12, 7, 1),
                (14, 4, 1),
            ],
            bass_octave: 2,
            chord_octave: 3,
            lead_octave: 5,
            bass_vol: 46,
            pad_vol: 32,
            lead_vol: 36,
            lead_offsets_a: [0, 2, 4, 2, 0, 2, 4, 2],
            lead_offsets_b: [0, 4, 2, 4, 0, 4, 2, 4],
        },
        "house" => StarterDef {
            label: "House",
            bpm: 122,
            scale: "MINOR",
            kit: 0, // BOOM
            drum_style: "house",
            swing: 0,
            bass_preset: "Saw Bass",
            pad_preset: "Warm Pad",
            lead_preset: "Glass Pluck",
            progression: &[0, 5, 2, 6],
            bass_pattern: &[(2, 0, 1), (6, 0, 1), (10, 4, 1), (14, 7, 1)],
            bass_octave: 2,
            chord_octave: 3,
            lead_octave: 5,
            bass_vol: 44,
            pad_vol: 36,
            lead_vol: 34,
            lead_offsets_a: [0, 4, 2, 4, 0, 4, 2, 4],
            lead_offsets_b: [0, 2, 4, 2, 0, 2, 4, 2],
        },
        "acid" => StarterDef {
            label: "Acid",
            bpm: 132,
            scale: "MINOR",
            kit: 3, // ELECTRO
            drum_style: "acid",
            swing: 0,
            bass_preset: "Acid Bass",
            pad_preset: "Hollow Pad",
            lead_preset: "Pluck Square",
            progression: &[0, 0, 5, 6],
            bass_pattern: &[
                (0, 0, 1),
                (2, 0, 1),
                (4, 7, 1),
                (6, 0, 1),
                (8, 4, 1),
                (10, 0, 1),
                (12, 7, 1),
                (14, 4, 1),
            ],
            bass_octave: 2,
            chord_octave: 3,
            lead_octave: 5,
            bass_vol: 48,
            pad_vol: 26,
            lead_vol: 32,
            lead_offsets_a: [0, 4, 7, 4, 0, 4, 7, 4],
            lead_offsets_b: [0, 7, 4, 7, 0, 4, 7, 2],
        },
        "synthwave" => StarterDef {
            label: "Synthwave",
            bpm: 108,
            scale: "MINOR",
            kit: 1, // PUNCH
            drum_style: "synthwave",
            swing: 0,
            bass_preset: "Saw Bass",
            pad_preset: "Warm Pad",
            lead_preset: "Pulse Lead",
            progression: &[0, 5, 2, 6],
            bass_pattern: &[
                (0, 0, 1),
                (2, 0, 1),
                (4, 7, 1),
                (6, 0, 1),
                (8, 0, 1),
                (10, 0, 1),
                (12, 7, 1),
                (14, 4, 1),
            ],
            bass_octave: 2,
            chord_octave: 3,
            lead_octave: 5,
            bass_vol: 44,
            pad_vol: 36,
            lead_vol: 36,
            lead_offsets_a: [0, 2, 4, 2, 0, 2, 4, 2],
            lead_offsets_b: [4, 2, 0, 2, 4, 2, 0, 2],
        },
        "chiptune" => StarterDef {
            label: "Chiptune",
            bpm: 150,
            scale: "MAJOR",
            kit: 1, // PUNCH
            drum_style: "basic",
            swing: 0,
            bass_preset: "SID Bass",
            pad_preset: "SID Pad",
            lead_preset: "SID Lead",
            progression: &[0, 5, 3, 4],
            bass_pattern: &[
                (0, 0, 1),
                (2, 4, 1),
                (4, 7, 1),
                (6, 4, 1),
                (8, 0, 1),
                (10, 4, 1),
                (12, 7, 1),
                (14, 4, 1),
            ],
            bass_octave: 2,
            chord_octave: 3,
            lead_octave: 5,
            bass_vol: 42,
            pad_vol: 28,
            lead_vol: 36,
            lead_offsets_a: [0, 2, 4, 2, 0, 2, 4, 2],
            lead_offsets_b: [0, 4, 2, 4, 0, 4, 2, 4],
        },
        "dnb" | "drumnbass" | "drumandbass" | "drumbass" | "jungle" => StarterDef {
            label: "Drum & Bass",
            bpm: 174,
            scale: "MINOR",
            kit: 1, // PUNCH
            drum_style: "dnb",
            swing: 0,
            bass_preset: "Saw Bass",
            pad_preset: "Hollow Pad",
            lead_preset: "Glass Pluck",
            progression: &[0, 5, 2, 6],
            bass_pattern: &[
                (0, 0, 2),
                (3, 0, 1),
                (6, 4, 2),
                (10, 0, 1),
                (12, 7, 1),
                (14, 0, 1),
            ],
            bass_octave: 2,
            chord_octave: 3,
            lead_octave: 5,
            bass_vol: 48,
            pad_vol: 26,
            lead_vol: 32,
            lead_offsets_a: [0, 4, 2, 4, 0, 4, 2, 4],
            lead_offsets_b: [0, 2, 4, 2, 0, 2, 4, 2],
        },
        "hiphop" | "boombap" | "lofi" => StarterDef {
            label: "Hip-Hop",
            bpm: 88,
            scale: "MINOR",
            kit: 2, // LO-FI
            drum_style: "hiphop",
            swing: 2,
            bass_preset: "Sub Sine",
            pad_preset: "Warm Pad",
            lead_preset: "Soft Bell",
            progression: &[0, 5, 2, 6],
            bass_pattern: &[(0, 0, 3), (6, 0, 3), (10, 4, 4), (14, 0, 2)],
            bass_octave: 2,
            chord_octave: 3,
            lead_octave: 5,
            bass_vol: 46,
            pad_vol: 34,
            lead_vol: 32,
            lead_offsets_a: [0, 2, 4, 2, 0, 2, 4, 2],
            lead_offsets_b: [0, 4, 2, 4, 0, 2, 4, 2],
        },
        "electro" => StarterDef {
            label: "Electro",
            bpm: 125,
            scale: "MINOR",
            kit: 3, // ELECTRO
            drum_style: "electro",
            swing: 0,
            bass_preset: "Deep Triangle",
            pad_preset: "Warm Pad",
            lead_preset: "Chip Square",
            progression: &[0, 5, 2, 6],
            bass_pattern: &[
                (0, 0, 1),
                (2, 0, 1),
                (4, 7, 1),
                (6, 0, 1),
                (8, 4, 1),
                (10, 0, 1),
                (12, 7, 1),
                (14, 4, 1),
            ],
            bass_octave: 2,
            chord_octave: 3,
            lead_octave: 5,
            bass_vol: 44,
            pad_vol: 32,
            lead_vol: 34,
            lead_offsets_a: [0, 4, 2, 4, 0, 4, 2, 4],
            lead_offsets_b: [0, 2, 4, 2, 0, 4, 2, 4],
        },
        _ => return None,
    };
    Some(d)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(s: &str) -> Json {
        Json::parse(s).unwrap()
    }

    #[test]
    fn list_presets_exposes_roles_tags_and_sustain_flags() {
        let mut s = AgentSession::from_new_song(4);
        let all = s.call_tool("list_presets", &Json::obj(vec![])).unwrap();
        let arr = all.as_array().unwrap();
        assert!(arr.len() >= 60);
        let find = |name: &str| {
            arr.iter()
                .find(|p| p.get("name").and_then(Json::as_str) == Some(name))
                .cloned()
                .unwrap_or_else(|| panic!("missing preset {name}"))
        };
        let saw = find("Saw Bass");
        assert_eq!(saw.get("role").and_then(Json::as_str), Some("bass"));
        assert_eq!(saw.get("looped").and_then(Json::as_bool), Some(true));
        assert_eq!(saw.get("needs_off").and_then(Json::as_bool), Some(true));
        assert!(saw
            .get("tags")
            .and_then(Json::as_array)
            .unwrap()
            .iter()
            .any(|t| t.as_str() == Some("sustained")));
        assert!(saw
            .get("register")
            .and_then(Json::as_str)
            .unwrap()
            .contains("low"));
        assert!(!saw
            .get("description")
            .and_then(Json::as_str)
            .unwrap_or("")
            .is_empty());

        let sid = find("SID Bass");
        assert_eq!(sid.get("role").and_then(Json::as_str), Some("bass"));
        assert_eq!(sid.get("needs_off").and_then(Json::as_bool), Some(true));
        assert!(sid
            .get("tags")
            .and_then(Json::as_array)
            .unwrap()
            .iter()
            .any(|t| t.as_str() == Some("sid")));

        let kick = find("Kick Deep");
        assert_eq!(kick.get("role").and_then(Json::as_str), Some("kick"));
        assert_eq!(kick.get("needs_off").and_then(Json::as_bool), Some(false));

        let bass = s
            .call_tool("list_presets", &parse(r#"{"role":"bass"}"#))
            .unwrap();
        let names: Vec<&str> = bass
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|p| p.get("name").and_then(Json::as_str))
            .collect();
        for want in ["Saw Bass", "Sub Sine", "Acid Bass", "SID Bass"] {
            assert!(names.contains(&want), "role bass missing {want}: {names:?}");
        }
        assert!(bass
            .as_array()
            .unwrap()
            .iter()
            .all(|p| p.get("role").and_then(Json::as_str) == Some("bass")));

        let sustained = s
            .call_tool("list_presets", &parse(r#"{"needs_off":true}"#))
            .unwrap();
        assert!(sustained
            .as_array()
            .unwrap()
            .iter()
            .all(|p| { p.get("needs_off").and_then(Json::as_bool) == Some(true) }));
        let sus_names: Vec<&str> = sustained
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|p| p.get("name").and_then(Json::as_str))
            .collect();
        assert!(sus_names.contains(&"Pulse Lead"));
        assert!(sus_names.contains(&"SID Bass"));

        let acid = s
            .call_tool("list_presets", &parse(r#"{"query":"acid"}"#))
            .unwrap();
        assert!(acid
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p.get("name").and_then(Json::as_str) == Some("Acid Bass")));
    }

    #[test]
    fn drum_kit_mapping_generate_drums_and_get_grid_roundtrip() {
        let mut s = AgentSession::from_new_song(4);
        let kit = s
            .call_tool(
                "create_grid_kit",
                &parse(r#"{"kit":"BOOM","base_channel":0}"#),
            )
            .unwrap();
        assert_eq!(kit.get("kit").and_then(Json::as_str), Some("BOOM"));
        assert_eq!(kit.get("kit_index").and_then(Json::as_i64), Some(0));
        assert_eq!(s.module.channels, 10);
        let voices = kit.get("voices").and_then(Json::as_array).unwrap();
        assert_eq!(voices.len(), 10);
        assert_eq!(voices[0].get("voice").and_then(Json::as_str), Some("Kick"));
        assert_eq!(voices[0].get("instrument").and_then(Json::as_i64), Some(1));
        assert_eq!(voices[0].get("channel").and_then(Json::as_i64), Some(0));
        assert_eq!(
            voices[3].get("voice").and_then(Json::as_str),
            Some("Closed Hat")
        );
        assert_eq!(voices[3].get("channel").and_then(Json::as_i64), Some(3));

        let depth = s.undo_depth();
        let gen = s
            .call_tool(
                "generate_drums",
                &parse(r#"{"grid_index":0,"style":"hiphop","bars":1,"fill_last_bar":true}"#),
            )
            .unwrap();
        assert_eq!(gen.get("changed").and_then(Json::as_bool), Some(true));
        assert_eq!(s.undo_depth(), depth + 1);
        assert!(gen.get("steps_written").and_then(Json::as_i64).unwrap() > 0);

        let grid = s
            .call_tool(
                "get_grid",
                &parse(r#"{"grid_index":0,"pattern":0,"page":0}"#),
            )
            .unwrap();
        assert_eq!(grid.get("pages").and_then(Json::as_i64), Some(4));
        let cols = grid.get("columns").and_then(Json::as_array).unwrap();
        assert_eq!(cols.len(), 10);
        assert_eq!(
            cols[0].get("hits").and_then(Json::as_str),
            Some("x.....x...x.....")
        );
        // Hip-hop snare at 4 and 12, plus the last-bar 16th roll at 12..15.
        assert_eq!(
            cols[1].get("hits").and_then(Json::as_str),
            Some("....x.......xxxx")
        );
        assert_eq!(
            cols[5].get("hits").and_then(Json::as_str),
            Some("..............x.")
        );
        let events = grid.get("events").and_then(Json::as_array).unwrap();
        assert!(!events.is_empty());
        assert!(events.iter().all(|e| e.get("column").is_some()));

        // Custom step override + swing EDx on an odd step.
        let custom = s
            .call_tool(
                "generate_drums",
                &parse(
                    r#"{"grid_index":0,"style":"basic","bars":1,"swing":3,"steps":{"kick":"xx.............."}}"#,
                ),
            )
            .unwrap();
        assert_eq!(custom.get("changed").and_then(Json::as_bool), Some(true));
        let cell = s.module.patterns[0].get(1, 0, 10);
        assert_eq!(cell.effect, FX_EXTENDED);
        assert_eq!(cell.param, 0xD3);
        let grid2 = s
            .call_tool(
                "get_grid",
                &parse(r#"{"grid_index":0,"pattern":0,"page":0}"#),
            )
            .unwrap();
        let cols2 = grid2.get("columns").and_then(Json::as_array).unwrap();
        assert_eq!(
            cols2[0].get("hits").and_then(Json::as_str),
            Some("xx..............")
        );
        // Snare pattern from style basic without fill_last_bar: 4 and 12.
        assert_eq!(
            cols2[1].get("hits").and_then(Json::as_str),
            Some("....x.......x...")
        );

        // Invalid style validates before undo/mutation.
        let before = s.undo_depth();
        assert!(s
            .call_tool(
                "generate_drums",
                &parse(r#"{"grid_index":0,"style":"polka"}"#),
            )
            .is_err());
        assert_eq!(s.undo_depth(), before);

        // Undo reverts the last generate_drums edit back to the previous groove.
        s.call_tool("undo", &Json::obj(vec![])).unwrap();
        assert_eq!(
            s.module.patterns[0].get(1, 0, 10).note,
            0,
            "undo should clear the custom kick hit at row 1"
        );
        assert_eq!(
            s.module.patterns[0].get(0, 0, 10).note,
            49,
            "undo should restore the previous hip-hop kick at row 0"
        );
    }

    #[test]
    fn create_starter_builds_playable_template_across_styles() {
        for style in [
            "techno",
            "house",
            "acid",
            "synthwave",
            "chiptune",
            "dnb",
            "hiphop",
            "electro",
        ] {
            let mut s = AgentSession::from_new_song(4);
            let res = s
                .call_tool(
                    "create_starter",
                    &parse(&format!(r#"{{"style":"{style}","bars":2}}"#)),
                )
                .unwrap_or_else(|e| panic!("{style} starter failed: {e}"));
            assert_eq!(s.module.channels, 16, "{style}");
            assert_eq!(s.module.orders, vec![0, 0, 1, 0], "{style}");
            assert_eq!(s.module.patterns.len(), 2, "{style}");
            assert_eq!(s.module.patterns[0].rows, 32, "{style}");
            assert_eq!(s.module.grids.len(), 1, "{style}");
            assert!(res.get("drums").and_then(Json::as_array).is_some());
            assert_eq!(
                res.get("progression_degrees")
                    .and_then(Json::as_array)
                    .unwrap()
                    .len(),
                4
            );
            // Instruments: 10 kit slots + bass/pad/lead = 13 configured slots.
            for slot in 0..13 {
                assert!(
                    !s.module.instruments[slot].is_unused_slot(),
                    "{style} slot {} unused",
                    slot + 1
                );
            }
            let comp = s
                .call_tool("analyze_composition", &Json::obj(vec![]))
                .unwrap();
            let codes: Vec<&str> = comp
                .get("issues")
                .and_then(Json::as_array)
                .unwrap()
                .iter()
                .filter_map(|i| i.get("code").and_then(Json::as_str))
                .collect();
            for bad in [
                "looped_note_without_off",
                "out_of_scale_notes",
                "note_without_instrument",
                "zero_volume_note",
                "empty_orders",
                "single_order",
            ] {
                assert!(
                    !codes.contains(&bad),
                    "{style} starter unexpectedly has {bad}: {codes:?}"
                );
            }
            let score = comp.get("scorecard").unwrap();
            let overall = score.get("overall").and_then(Json::as_i64).unwrap();
            assert!(
                overall >= 60,
                "{style} starter score too low: {overall} {score:?}"
            );
        }
    }

    #[test]
    fn create_starter_parameters_and_validation() {
        let mut s = AgentSession::from_new_song(4);
        let res = s
            .call_tool(
                "create_starter",
                &parse(
                    r#"{"style":"techno","key":"A","scale":"DORIAN","bpm":140,"bars":4,"channels":16,"name":"A Dorian Jam","seed":2}"#,
                ),
            )
            .unwrap();
        assert_eq!(res.get("key").and_then(Json::as_str), Some("A"));
        assert_eq!(res.get("scale").and_then(Json::as_str), Some("DORIAN"));
        assert_eq!(res.get("bpm").and_then(Json::as_i64), Some(140));
        assert_eq!(s.module.name, "A Dorian Jam");
        assert_eq!(s.module.bpm, 140);
        assert_eq!(s.module.scale_root_pc(), 9);
        assert_eq!(s.module.scale_name(), "DORIAN");
        assert!(s.module.scale_lock);

        let depth = s.undo_depth();
        let before_name = s.module.name.clone();
        assert!(s
            .call_tool("create_starter", &parse(r#"{"style":"polka"}"#))
            .is_err());
        assert!(s
            .call_tool(
                "create_starter",
                &parse(r#"{"style":"techno","scale":"BOGUS"}"#)
            )
            .is_err());
        assert!(s
            .call_tool(
                "create_starter",
                &parse(r#"{"style":"techno","channels":8}"#)
            )
            .is_err());
        assert_eq!(s.undo_depth(), depth);
        assert_eq!(s.module.name, before_name);

        // create_starter is one undoable step back to the previous song.
        s.call_tool("undo", &Json::obj(vec![])).unwrap();
        assert_eq!(s.module.channels, 4);
        assert_eq!(s.module.name, "");
        assert!(s.module.grids.is_empty());
    }

    #[test]
    fn get_grid_reads_loom3_acid_steps_and_columns() {
        let mut s = AgentSession::from_new_song(4);
        let created = s
            .call_tool("create_loom3_acid", &Json::obj(vec![]))
            .unwrap();
        let gi = created.get("grid_index").and_then(Json::as_usize).unwrap();
        let grid = s
            .call_tool(
                "get_grid",
                &parse(&format!(r#"{{"grid_index":{gi},"pattern":0,"page":0}}"#)),
            )
            .unwrap();
        assert_eq!(grid.get("is_acid").and_then(Json::as_bool), Some(true));
        let cols = grid.get("columns").and_then(Json::as_array).unwrap();
        assert_eq!(cols.len(), 1);
        assert_eq!(
            cols[0].get("hits").and_then(Json::as_str).map(|s| s.len()),
            Some(16)
        );
        let steps = grid.get("acid_steps").and_then(Json::as_array).unwrap();
        assert_eq!(steps.len(), 16);
        assert!(steps.iter().any(|st| {
            matches!(
                st.get("gate").and_then(Json::as_str),
                Some("hit") | Some("tie") | Some("off")
            )
        }));
    }
}
