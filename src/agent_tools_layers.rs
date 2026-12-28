//! Mixed-layer instrument tools, full Sound Lab parameter editing, and
//! higher-level motion recipes (pattern effects + automation curves).

use std::path::PathBuf;

use crate::agent_api::{parse_instrument_slot, AgentSession};
use crate::agent_tools_gen_common::round2;
use crate::json::Json;
use crate::model::{
    AcidPatch, AutomationLane, AutomationParam, AutomationPoint, LoopType, Module, Sample,
    SidPatch, MAX_AUTOMATION_LANES, MAX_AUTOMATION_POINTS, MAX_CHANNELS,
    MAX_SAMPLES_PER_INSTRUMENT,
};
use crate::music_theory::SeededRng;
use crate::synth::{
    generate_sound, preset_count, preset_info, preset_params, SoundModel, SoundParams,
};

fn parse_slot_arg(args: &Json) -> Result<usize, String> {
    args.get("slot").and_then(parse_instrument_slot).ok_or(
        "missing/invalid 1-based 'slot' (decimal 1..=128 or UI hex like \"0D\" = slot 13)".into(),
    )
}

fn parse_layer_arg(args: &Json, default: Option<usize>) -> Result<usize, String> {
    match args.get("layer").or_else(|| args.get("layer_index")) {
        Some(v) => v
            .as_usize()
            .ok_or("'layer' must be a non-negative 0-based layer index".into()),
        None => default.ok_or("missing 'layer' (0-based layer index)".into()),
    }
}

fn parse_model_name(s: &str) -> Result<SoundModel, String> {
    match s.trim().to_ascii_lowercase().as_str() {
        "synth" | "synthesizer" => Ok(SoundModel::Synth),
        "drum" | "drums" | "perc" => Ok(SoundModel::Drum),
        "fx" | "effect" | "sfx" => Ok(SoundModel::Fx),
        "sid" | "chiptune" | "chip" | "c64" => Ok(SoundModel::Sid),
        "acid" | "loom3" | "loom3 acid" | "303" => Ok(SoundModel::Acid),
        other => Err(format!(
            "unknown layer type '{other}' (use synth, drum, fx, sid, acid or audio)"
        )),
    }
}

fn layer_type_name(model: SoundModel) -> &'static str {
    match model {
        SoundModel::Synth => "synth",
        SoundModel::Drum => "drum",
        SoundModel::Fx => "fx",
        SoundModel::Sid => "sid",
        SoundModel::Acid => "acid",
    }
}

pub(crate) fn find_preset_for_model(
    model: Option<SoundModel>,
    name: &str,
) -> Result<usize, String> {
    let mut fallback = None;
    for i in 0..preset_count() {
        let info = preset_info(i);
        if info.name.eq_ignore_ascii_case(name.trim()) {
            if let Some(m) = model {
                if info.model == m {
                    return Ok(i);
                }
                fallback = fallback.or(Some(info.model));
            } else {
                return Ok(i);
            }
        }
    }
    if let Some(m) = fallback {
        return Err(format!(
            "preset '{}' is a {} preset, not {}",
            name,
            layer_type_name(m),
            layer_type_name(model.unwrap())
        ));
    }
    match model {
        Some(m) => Err(format!(
            "unknown {} preset '{}' (use list_presets model={})",
            layer_type_name(m),
            name,
            layer_type_name(m)
        )),
        None => Err(format!("unknown preset '{name}' (use list_presets)")),
    }
}

fn apply_u64(obj: &Json, key: &str, out: &mut u64) -> bool {
    if let Some(v) = obj.get(key).and_then(Json::as_u64) {
        *out = v;
        true
    } else {
        false
    }
}

fn apply_i64(obj: &Json, key: &str, out: &mut i64) -> bool {
    if let Some(v) = obj.get(key).and_then(Json::as_i64) {
        *out = v;
        true
    } else {
        false
    }
}

fn apply_synth_fields(params: &mut SoundParams, obj: &Json) -> bool {
    let mut dirty = false;
    let mut v;
    if let Some(b) = obj.get("looped").and_then(Json::as_bool) {
        params.looped = b;
        dirty = true;
    }
    v = params.waveform as u64;
    if apply_u64(obj, "waveform", &mut v) {
        params.waveform = v.min(4) as u8;
        dirty = true;
    }
    v = params.brightness as u64;
    if apply_u64(obj, "brightness", &mut v) {
        params.brightness = v.clamp(1, 16) as u8;
        dirty = true;
    }
    v = params.pulse_width as u64;
    if apply_u64(obj, "pulse_width", &mut v) {
        params.pulse_width = v.clamp(5, 95) as u8;
        dirty = true;
    }
    v = params.sub_mix as u64;
    if apply_u64(obj, "sub_mix", &mut v) {
        params.sub_mix = v.min(64) as u8;
        dirty = true;
    }
    let mut iv = params.pitch_start as i64;
    if apply_i64(obj, "pitch_start", &mut iv) {
        params.pitch_start = iv.clamp(-48, 48) as i8;
        dirty = true;
    }
    iv = params.pitch_end as i64;
    if apply_i64(obj, "pitch_end", &mut iv) {
        params.pitch_end = iv.clamp(-48, 48) as i8;
        dirty = true;
    }
    v = params.pitch_time_ms as u64;
    if apply_u64(obj, "pitch_time_ms", &mut v) {
        params.pitch_time_ms = v.clamp(0, 500) as u16;
        dirty = true;
    }
    v = params.attack_ms as u64;
    if apply_u64(obj, "attack_ms", &mut v) {
        params.attack_ms = v.clamp(0, 300) as u16;
        dirty = true;
    }
    v = params.decay_pct as u64;
    if apply_u64(obj, "decay_pct", &mut v) {
        params.decay_pct = v.min(100) as u8;
        dirty = true;
    }
    v = params.synth_length_ms as u64;
    if apply_u64(obj, "synth_length_ms", &mut v) {
        params.synth_length_ms = v.clamp(40, 2000) as u16;
        dirty = true;
    }
    dirty
}

fn apply_drum_fields(params: &mut SoundParams, obj: &Json) -> bool {
    let mut dirty = false;
    let mut v;
    v = params.drum_pitch_start as u64;
    if apply_u64(obj, "drum_pitch_start", &mut v) {
        params.drum_pitch_start = v.clamp(20, 2000) as u16;
        dirty = true;
    }
    v = params.drum_pitch_end as u64;
    if apply_u64(obj, "drum_pitch_end", &mut v) {
        params.drum_pitch_end = v.clamp(20, 1000) as u16;
        dirty = true;
    }
    v = params.drum_pitch_decay as u64;
    if apply_u64(obj, "drum_pitch_decay", &mut v) {
        params.drum_pitch_decay = v.clamp(5, 1000) as u16;
        dirty = true;
    }
    v = params.drum_length_ms as u64;
    if apply_u64(obj, "drum_length_ms", &mut v) {
        params.drum_length_ms = v.clamp(20, 2000) as u16;
        dirty = true;
    }
    v = params.drum_body_decay as u64;
    if apply_u64(obj, "drum_body_decay", &mut v) {
        params.drum_body_decay = v.clamp(5, 2000) as u16;
        dirty = true;
    }
    v = params.noise_mix as u64;
    if apply_u64(obj, "noise_mix", &mut v) {
        params.noise_mix = v.min(100) as u8;
        dirty = true;
    }
    v = params.noise_decay as u64;
    if apply_u64(obj, "noise_decay", &mut v) {
        params.noise_decay = v.clamp(5, 2000) as u16;
        dirty = true;
    }
    v = params.noise_tone as u64;
    if apply_u64(obj, "noise_tone", &mut v) {
        params.noise_tone = v.min(100) as u8;
        dirty = true;
    }
    v = params.click as u64;
    if apply_u64(obj, "click", &mut v) {
        params.click = v.min(64) as u8;
        dirty = true;
    }
    dirty
}

fn apply_fx_fields(params: &mut SoundParams, obj: &Json) -> bool {
    let mut dirty = false;
    let mut v;
    v = params.fx_duration_ms as u64;
    if apply_u64(obj, "fx_duration_ms", &mut v) {
        params.fx_duration_ms = v.clamp(100, 2000) as u16;
        dirty = true;
    }
    v = params.fx_start_hz as u64;
    if apply_u64(obj, "fx_start_hz", &mut v) {
        params.fx_start_hz = v.clamp(40, 4000) as u16;
        dirty = true;
    }
    v = params.fx_end_hz as u64;
    if apply_u64(obj, "fx_end_hz", &mut v) {
        params.fx_end_hz = v.clamp(40, 4000) as u16;
        dirty = true;
    }
    v = params.fx_tone_mix as u64;
    if apply_u64(obj, "fx_tone_mix", &mut v) {
        params.fx_tone_mix = v.min(64) as u8;
        dirty = true;
    }
    v = params.fx_filter as u64;
    if apply_u64(obj, "fx_filter", &mut v) {
        params.fx_filter = v.clamp(5, 100) as u8;
        dirty = true;
    }
    dirty
}

fn apply_sid_fields(sid: &mut SidPatch, obj: &Json) -> bool {
    let mut dirty = false;
    let mut v;
    v = sid.model as u64;
    if apply_u64(obj, "model", &mut v) {
        sid.model = v.min(1) as u8;
        dirty = true;
    }
    v = sid.model as u64;
    if apply_u64(obj, "chip", &mut v) {
        sid.model = v.min(1) as u8;
        dirty = true;
    }
    v = sid.clock as u64;
    if apply_u64(obj, "clock", &mut v) {
        sid.clock = v.min(1) as u8;
        dirty = true;
    }
    v = sid.waveform as u64;
    if apply_u64(obj, "waveform", &mut v) {
        sid.waveform = v.min(7) as u8;
        dirty = true;
    }
    v = sid.pulse_width as u64;
    if apply_u64(obj, "pulse_width", &mut v) {
        sid.pulse_width = v.clamp(1, 99) as u8;
        dirty = true;
    }
    v = sid.attack as u64;
    if apply_u64(obj, "attack", &mut v) {
        sid.attack = v.min(15) as u8;
        dirty = true;
    }
    v = sid.decay as u64;
    if apply_u64(obj, "decay", &mut v) {
        sid.decay = v.min(15) as u8;
        dirty = true;
    }
    v = sid.sustain as u64;
    if apply_u64(obj, "sustain", &mut v) {
        sid.sustain = v.min(15) as u8;
        dirty = true;
    }
    v = sid.release as u64;
    if apply_u64(obj, "release", &mut v) {
        sid.release = v.min(15) as u8;
        dirty = true;
    }
    v = sid.cutoff as u64;
    if apply_u64(obj, "cutoff", &mut v) {
        sid.cutoff = v.min(2047) as u16;
        dirty = true;
    }
    v = sid.resonance as u64;
    if apply_u64(obj, "resonance", &mut v) {
        sid.resonance = v.min(15) as u8;
        dirty = true;
    }
    v = sid.filter_mode as u64;
    if apply_u64(obj, "filter_mode", &mut v) {
        sid.filter_mode = v.min(4) as u8;
        dirty = true;
    }
    let mut iv = sid.filter_env_amount as i64;
    if apply_i64(obj, "filter_env_amount", &mut iv) {
        sid.filter_env_amount = iv.clamp(-100, 100) as i16;
        dirty = true;
    }
    v = sid.filter_env_decay as u64;
    if apply_u64(obj, "filter_env_decay", &mut v) {
        sid.filter_env_decay = v.min(255) as u8;
        dirty = true;
    }
    v = sid.pwm_rate as u64;
    if apply_u64(obj, "pwm_rate", &mut v) {
        sid.pwm_rate = v.min(255) as u8;
        dirty = true;
    }
    v = sid.pwm_depth as u64;
    if apply_u64(obj, "pwm_depth", &mut v) {
        sid.pwm_depth = v.min(100) as u8;
        dirty = true;
    }
    if let Some(b) = obj.get("legato").and_then(Json::as_bool) {
        sid.legato = b;
        dirty = true;
    }
    if let Some(b) = obj.get("ring_mod").and_then(Json::as_bool) {
        sid.ring_mod = b;
        dirty = true;
    }
    if let Some(b) = obj.get("sync").and_then(Json::as_bool) {
        sid.sync = b;
        dirty = true;
    }
    iv = sid.mod_pitch as i64;
    if apply_i64(obj, "mod_pitch", &mut iv) {
        sid.mod_pitch = iv.clamp(-48, 48) as i8;
        dirty = true;
    }
    dirty
}

fn apply_acid_fields(acid: &mut AcidPatch, obj: &Json) -> bool {
    let mut dirty = false;
    if let Some(v) = obj.get("waveform") {
        if let Some(s) = v.as_str() {
            match s.trim().to_ascii_lowercase().as_str() {
                "saw" | "sawtooth" | "0" => {
                    acid.waveform = 0;
                    dirty = true;
                }
                "square" | "sq" | "hollow" | "1" => {
                    acid.waveform = 1;
                    dirty = true;
                }
                _ => {}
            }
        } else if let Some(n) = v.as_u64() {
            acid.waveform = n.min(1) as u8;
            dirty = true;
        }
    }
    let mut iv = acid.tuning as i64;
    if apply_i64(obj, "tuning", &mut iv) {
        acid.tuning = iv.clamp(-24, 24) as i8;
        dirty = true;
    }
    let mut v;
    v = acid.cutoff as u64;
    if apply_u64(obj, "cutoff", &mut v) {
        acid.cutoff = v.min(100) as u8;
        dirty = true;
    }
    v = acid.resonance as u64;
    if apply_u64(obj, "resonance", &mut v) {
        acid.resonance = v.min(100) as u8;
        dirty = true;
    }
    v = acid.env_mod as u64;
    if apply_u64(obj, "env_mod", &mut v) {
        acid.env_mod = v.min(100) as u8;
        dirty = true;
    }
    v = acid.decay as u64;
    if apply_u64(obj, "decay", &mut v) {
        acid.decay = v.min(100) as u8;
        dirty = true;
    }
    v = acid.accent as u64;
    if apply_u64(obj, "accent", &mut v) {
        acid.accent = v.min(100) as u8;
        dirty = true;
    }
    v = acid.drive as u64;
    if apply_u64(obj, "drive", &mut v) {
        acid.drive = v.min(100) as u8;
        dirty = true;
    }
    macro_rules! acid_pct {
        ($key:literal, $field:expr) => {
            let mut v = $field as u64;
            if apply_u64(obj, $key, &mut v) {
                $field = v.min(100) as u8;
                dirty = true;
            }
        };
    }
    acid_pct!("filter_attack", acid.filter_attack);
    acid_pct!("amp_decay", acid.amp_decay);
    acid_pct!("amp_release", acid.amp_release);
    acid_pct!("slide_time", acid.slide_time);
    acid_pct!("key_track", acid.key_track);
    acid_pct!("accent_decay", acid.accent_decay);
    acid_pct!("sub_level", acid.sub_level);
    acid_pct!("pre_drive", acid.pre_drive);
    v = acid.pulse_width as u64;
    if apply_u64(obj, "pulse_width", &mut v) {
        acid.pulse_width = v.clamp(5, 95) as u8;
        dirty = true;
    }
    dirty
}

/// Apply full Sound Lab fields from flat keys and/or nested
/// `synth/drum/fx/sid/acid` objects (also under a `params` object).
pub(crate) fn apply_sound_lab_fields(
    params: &mut SoundParams,
    args: &Json,
) -> Result<bool, String> {
    let mut dirty = false;
    let params_obj = args.get("params");
    let get =
        |k: &str| -> Option<&Json> { args.get(k).or_else(|| params_obj.and_then(|p| p.get(k))) };
    if let Some(v) = get("seed").and_then(Json::as_u64) {
        params.seed = v.min(65535) as u16;
        dirty = true;
    }
    if let Some(v) = get("looped").and_then(Json::as_bool) {
        params.looped = v;
        dirty = true;
    }
    let nested = |k: &str| -> Option<&Json> { get(k).filter(|v| v.as_object().is_some()) };
    match params.model {
        SoundModel::Synth => {
            if let Some(obj) = nested("synth") {
                dirty |= apply_synth_fields(params, obj);
            }
            // Flat keys on args/params.
            let synth_keys = [
                "waveform",
                "looped",
                "brightness",
                "pulse_width",
                "sub_mix",
                "pitch_start",
                "pitch_end",
                "pitch_time_ms",
                "attack_ms",
                "decay_pct",
                "synth_length_ms",
            ];
            let mut pairs = Vec::new();
            for k in synth_keys {
                if let Some(v) = get(k) {
                    pairs.push((k.to_string(), v.clone()));
                }
            }
            if !pairs.is_empty() {
                dirty |= apply_synth_fields(params, &Json::Object(pairs));
            }
        }
        SoundModel::Drum => {
            if let Some(obj) = nested("drum") {
                dirty |= apply_drum_fields(params, obj);
            }
            let drum_keys = [
                "drum_pitch_start",
                "drum_pitch_end",
                "drum_pitch_decay",
                "drum_length_ms",
                "drum_body_decay",
                "noise_mix",
                "noise_decay",
                "noise_tone",
                "click",
            ];
            let mut pairs = Vec::new();
            for k in drum_keys {
                if let Some(v) = get(k) {
                    pairs.push((k.to_string(), v.clone()));
                }
            }
            if !pairs.is_empty() {
                dirty |= apply_drum_fields(params, &Json::Object(pairs));
            }
        }
        SoundModel::Fx => {
            if let Some(obj) = nested("fx") {
                dirty |= apply_fx_fields(params, obj);
            }
            let fx_keys = [
                "fx_duration_ms",
                "fx_start_hz",
                "fx_end_hz",
                "fx_tone_mix",
                "fx_filter",
            ];
            let mut pairs = Vec::new();
            for k in fx_keys {
                if let Some(v) = get(k) {
                    pairs.push((k.to_string(), v.clone()));
                }
            }
            if !pairs.is_empty() {
                dirty |= apply_fx_fields(params, &Json::Object(pairs));
            }
        }
        SoundModel::Sid => {
            let mut sid = params.sid;
            if let Some(obj) = nested("sid") {
                dirty |= apply_sid_fields(&mut sid, obj);
            }
            // Top-level flat SID fields (strings like type/model are ignored by apply_sid_fields).
            let mut pairs = Vec::new();
            for k in [
                "model",
                "chip",
                "clock",
                "waveform",
                "pulse_width",
                "attack",
                "decay",
                "sustain",
                "release",
                "cutoff",
                "resonance",
                "filter_mode",
                "filter_env_amount",
                "filter_env_decay",
                "pwm_rate",
                "pwm_depth",
                "legato",
                "ring_mod",
                "sync",
                "mod_pitch",
            ] {
                if let Some(v) = get(k) {
                    pairs.push((k.to_string(), v.clone()));
                }
            }
            if !pairs.is_empty() {
                dirty |= apply_sid_fields(&mut sid, &Json::Object(pairs));
            }
            params.sid = sid;
        }
        SoundModel::Acid => {
            let mut acid = params.acid;
            if let Some(obj) = nested("acid").or_else(|| nested("loom3")) {
                dirty |= apply_acid_fields(&mut acid, obj);
            }
            let mut pairs = Vec::new();
            for k in [
                "waveform",
                "tuning",
                "cutoff",
                "resonance",
                "env_mod",
                "decay",
                "accent",
                "drive",
                "pre_drive",
                "filter_attack",
                "amp_decay",
                "amp_release",
                "slide_time",
                "key_track",
                "accent_decay",
                "pulse_width",
                "sub_level",
            ] {
                if let Some(v) = get(k) {
                    pairs.push((k.to_string(), v.clone()));
                }
            }
            if !pairs.is_empty() {
                dirty |= apply_acid_fields(&mut acid, &Json::Object(pairs));
            }
            params.acid = acid;
        }
    }
    Ok(dirty)
}

pub(crate) fn has_sound_lab_fields(args: &Json) -> bool {
    let keys = [
        "params",
        "synth",
        "drum",
        "fx",
        "sid",
        "acid",
        "loom3",
        "seed",
        "looped",
        "waveform",
        "brightness",
        "pulse_width",
        "sub_mix",
        "pitch_start",
        "pitch_end",
        "pitch_time_ms",
        "attack_ms",
        "decay_pct",
        "synth_length_ms",
        "drum_pitch_start",
        "drum_pitch_end",
        "drum_pitch_decay",
        "drum_length_ms",
        "drum_body_decay",
        "noise_mix",
        "noise_decay",
        "noise_tone",
        "click",
        "fx_duration_ms",
        "fx_start_hz",
        "fx_end_hz",
        "fx_tone_mix",
        "fx_filter",
        "model",
        "chip",
        "clock",
        "attack",
        "decay",
        "sustain",
        "release",
        "cutoff",
        "resonance",
        "filter_mode",
        "filter_env_amount",
        "filter_env_decay",
        "pwm_rate",
        "pwm_depth",
        "legato",
        "ring_mod",
        "sync",
        "mod_pitch",
        "tuning",
        "env_mod",
        "accent",
        "drive",
        "pre_drive",
        "filter_attack",
        "amp_decay",
        "amp_release",
        "slide_time",
        "key_track",
        "accent_decay",
        "sub_level",
    ];
    keys.iter().any(|k| args.get(k).is_some())
}

fn load_audio_layer_sample(path_str: &str, name: &str, args: &Json) -> Result<Sample, String> {
    let path = PathBuf::from(path_str);
    if !path.is_file() {
        return Err(format!("audio file not found: {}", path.display()));
    }
    let audio = crate::audiofile::load_audio_file(&path).map_err(|e| e.to_string())?;
    let default_name = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Sample");
    let layer_name: String = if name.trim().is_empty() {
        default_name.chars().take(22).collect()
    } else {
        name.chars().take(22).collect()
    };
    let mut smp = crate::audiofile::audio_to_sample(&audio, &layer_name);
    smp.name = layer_name;
    if let Some(lm) = args.get("loop_mode").and_then(Json::as_str) {
        smp.loop_type = match lm.trim().to_ascii_lowercase().as_str() {
            "none" | "off" => LoopType::None,
            "forward" | "fwd" | "loop" => LoopType::Forward,
            "pingpong" | "bidi" | "ping-pong" => LoopType::PingPong,
            other => return Err(format!("invalid loop_mode '{other}'")),
        };
    }
    let frames = smp.frames();
    if let Some(v) = args.get("loop_start").and_then(Json::as_usize) {
        smp.loop_start = v.min(frames.saturating_sub(1)) as u32;
    }
    if let Some(v) = args.get("loop_length").and_then(Json::as_usize) {
        smp.loop_length = v.min(frames.saturating_sub(smp.loop_start as usize)) as u32;
    }
    if smp.loop_type != LoopType::None && smp.loop_length < 2 {
        smp.loop_type = LoopType::None;
        smp.loop_start = 0;
        smp.loop_length = 0;
    }
    if let Some(v) = args.get("volume").and_then(Json::as_u64) {
        smp.volume = v.min(64) as u8;
    }
    if let Some(v) = args.get("panning").and_then(Json::as_u64) {
        smp.panning = v.min(255) as u8;
    }
    if let Some(v) = args.get("finetune").and_then(Json::as_i64) {
        smp.finetune = v.clamp(-128, 127) as i8;
    }
    if let Some(v) = args.get("relative_note").and_then(Json::as_i64) {
        smp.rel_note = v.clamp(-96, 95) as i8;
    }
    Ok(smp)
}

fn generated_layer_sample(
    model: SoundModel,
    preset: Option<&str>,
    layer_name: Option<&str>,
    args: &Json,
) -> Result<Sample, String> {
    let pi = match preset {
        Some(p) => Some(find_preset_for_model(Some(model), p)?),
        None => None,
    };
    let mut params = match pi {
        Some(i) => preset_params(i),
        None => SoundParams::defaults(model),
    };
    params.model = model;
    apply_sound_lab_fields(&mut params, args)?;
    let name_src = layer_name
        .map(|s| s.to_string())
        .or_else(|| pi.map(|i| preset_info(i).name.to_string()))
        .unwrap_or_else(|| params.model.init_name().to_string());
    let clean: String = name_src.chars().take(22).collect();
    let mut smp = generate_sound(&params, &clean);
    smp.name = clean;
    smp.generator = Some(Box::new(params));
    if let Some(v) = args.get("volume").and_then(Json::as_u64) {
        smp.volume = v.min(64) as u8;
    }
    if let Some(v) = args.get("panning").and_then(Json::as_u64) {
        smp.panning = v.min(255) as u8;
    }
    if let Some(v) = args.get("finetune").and_then(Json::as_i64) {
        smp.finetune = v.clamp(-128, 127) as i8;
    }
    if let Some(v) = args.get("relative_note").and_then(Json::as_i64) {
        smp.rel_note = v.clamp(-96, 95) as i8;
    }
    Ok(smp)
}

/// Convert a legacy instrument-level SID patch into a normal SID sample layer.
pub(crate) fn convert_legacy_sid_to_layer(module: &mut Module, slot: usize) -> bool {
    let Some(ins) = module.instruments.get_mut(slot - 1) else {
        return false;
    };
    let Some(patch) = ins.sid.take() else {
        return false;
    };
    let base = if ins.name.is_empty() {
        "SID".to_string()
    } else {
        ins.name.chars().take(16).collect::<String>()
    };
    let mut params = SoundParams::defaults(SoundModel::Sid);
    params.sid = patch;
    let mut sample = generate_sound(&params, &format!("{base} SID"));
    sample.name = "SID Layer".into();
    ins.samples.clear();
    ins.sample_map = [0; 96];
    ins.samples.push(sample);
    module.modified = true;
    true
}

/// Full Sound Lab parameter object for an agent, shaped so it can be passed
/// back as `params` to edit_layer/set_instrument_params/set_sid_patch.
pub(crate) fn generator_params_json(gen: &SoundParams) -> Json {
    let mut fields = vec![
        ("model", Json::str(layer_type_name(gen.model))),
        ("seed", Json::int(gen.seed as i64)),
        ("looped", Json::Bool(gen.looped)),
    ];
    match gen.model {
        SoundModel::Synth => {
            fields.push((
                "synth",
                Json::obj(vec![
                    ("waveform", Json::int(gen.waveform as i64)),
                    ("looped", Json::Bool(gen.looped)),
                    ("brightness", Json::int(gen.brightness as i64)),
                    ("pulse_width", Json::int(gen.pulse_width as i64)),
                    ("sub_mix", Json::int(gen.sub_mix as i64)),
                    ("pitch_start", Json::int(gen.pitch_start as i64)),
                    ("pitch_end", Json::int(gen.pitch_end as i64)),
                    ("pitch_time_ms", Json::int(gen.pitch_time_ms as i64)),
                    ("attack_ms", Json::int(gen.attack_ms as i64)),
                    ("decay_pct", Json::int(gen.decay_pct as i64)),
                    ("synth_length_ms", Json::int(gen.synth_length_ms as i64)),
                ]),
            ));
        }
        SoundModel::Drum => {
            fields.push((
                "drum",
                Json::obj(vec![
                    ("drum_pitch_start", Json::int(gen.drum_pitch_start as i64)),
                    ("drum_pitch_end", Json::int(gen.drum_pitch_end as i64)),
                    ("drum_pitch_decay", Json::int(gen.drum_pitch_decay as i64)),
                    ("drum_length_ms", Json::int(gen.drum_length_ms as i64)),
                    ("drum_body_decay", Json::int(gen.drum_body_decay as i64)),
                    ("noise_mix", Json::int(gen.noise_mix as i64)),
                    ("noise_decay", Json::int(gen.noise_decay as i64)),
                    ("noise_tone", Json::int(gen.noise_tone as i64)),
                    ("click", Json::int(gen.click as i64)),
                ]),
            ));
        }
        SoundModel::Fx => {
            fields.push((
                "fx",
                Json::obj(vec![
                    ("fx_duration_ms", Json::int(gen.fx_duration_ms as i64)),
                    ("fx_start_hz", Json::int(gen.fx_start_hz as i64)),
                    ("fx_end_hz", Json::int(gen.fx_end_hz as i64)),
                    ("fx_tone_mix", Json::int(gen.fx_tone_mix as i64)),
                    ("fx_filter", Json::int(gen.fx_filter as i64)),
                ]),
            ));
        }
        SoundModel::Sid => {
            let sid = &gen.sid;
            fields.push((
                "sid",
                Json::obj(vec![
                    ("model", Json::int(sid.model as i64)),
                    ("clock", Json::int(sid.clock as i64)),
                    ("waveform", Json::int(sid.waveform as i64)),
                    ("pulse_width", Json::int(sid.pulse_width as i64)),
                    ("attack", Json::int(sid.attack as i64)),
                    ("decay", Json::int(sid.decay as i64)),
                    ("sustain", Json::int(sid.sustain as i64)),
                    ("release", Json::int(sid.release as i64)),
                    ("cutoff", Json::int(sid.cutoff as i64)),
                    ("resonance", Json::int(sid.resonance as i64)),
                    ("filter_mode", Json::int(sid.filter_mode as i64)),
                    ("filter_env_amount", Json::int(sid.filter_env_amount as i64)),
                    ("filter_env_decay", Json::int(sid.filter_env_decay as i64)),
                    ("pwm_rate", Json::int(sid.pwm_rate as i64)),
                    ("pwm_depth", Json::int(sid.pwm_depth as i64)),
                    ("legato", Json::Bool(sid.legato)),
                    ("ring_mod", Json::Bool(sid.ring_mod)),
                    ("sync", Json::Bool(sid.sync)),
                    ("mod_pitch", Json::int(sid.mod_pitch as i64)),
                ]),
            ));
        }
        SoundModel::Acid => {
            let a = &gen.acid;
            fields.push((
                "acid",
                Json::obj(vec![
                    (
                        "waveform",
                        Json::str(if a.waveform == 0 { "saw" } else { "square" }),
                    ),
                    ("tuning", Json::int(a.tuning as i64)),
                    ("cutoff", Json::int(a.cutoff as i64)),
                    ("resonance", Json::int(a.resonance as i64)),
                    ("env_mod", Json::int(a.env_mod as i64)),
                    ("decay", Json::int(a.decay as i64)),
                    ("accent", Json::int(a.accent as i64)),
                    ("drive", Json::int(a.drive as i64)),
                    ("pre_drive", Json::int(a.pre_drive as i64)),
                    ("filter_attack", Json::int(a.filter_attack as i64)),
                    ("amp_decay", Json::int(a.amp_decay as i64)),
                    ("amp_release", Json::int(a.amp_release as i64)),
                    ("slide_time", Json::int(a.slide_time as i64)),
                    ("key_track", Json::int(a.key_track as i64)),
                    ("accent_decay", Json::int(a.accent_decay as i64)),
                    ("pulse_width", Json::int(a.pulse_width as i64)),
                    ("sub_level", Json::int(a.sub_level as i64)),
                ]),
            ));
        }
    }
    Json::obj(fields)
}

/// Rebuild a generated layer after parameter changes, preserving layer-level
/// metadata.
pub(crate) fn rebuild_generated_sample(params: SoundParams, old: &Sample) -> Sample {
    let mut rebuilt = generate_sound(&params, &old.name);
    rebuilt.name = old.name.clone();
    rebuilt.volume = old.volume;
    rebuilt.panning = old.panning;
    rebuilt.finetune = old.finetune;
    rebuilt.rel_note = old.rel_note;
    rebuilt.generator = Some(Box::new(params));
    rebuilt
}

impl AgentSession {
    pub(crate) fn add_layer(&mut self, args: &Json) -> Result<Json, String> {
        let slot = parse_slot_arg(args)?;
        let dry_run = args.get("dry_run").and_then(Json::as_bool).unwrap_or(false);
        let type_raw = args
            .get("type")
            .or_else(|| args.get("layer_type"))
            .or_else(|| args.get("model"))
            .and_then(Json::as_str)
            .map(|s| s.to_string());
        let preset = args.get("preset").and_then(Json::as_str);
        let path = args.get("path").and_then(Json::as_str);
        let model_opt = match type_raw.as_deref() {
            Some(s) if s.eq_ignore_ascii_case("audio") || s.eq_ignore_ascii_case("sample") => None,
            Some(s) => Some(parse_model_name(s)?),
            None => {
                if path.is_some() {
                    None
                } else if let Some(p) = preset {
                    let idx = find_preset_for_model(None, p)?;
                    Some(preset_info(idx).model)
                } else {
                    Some(SoundModel::Synth)
                }
            }
        };
        let is_audio = model_opt.is_none();
        if is_audio && path.is_none() {
            return Err("audio layers need 'path' (WAV/MP3/FLAC)".into());
        }
        if !is_audio && path.is_some() {
            return Err(
                "'path' is only valid for type:'audio' (sound-design layers use preset/params)"
                    .into(),
            );
        }
        let name = args.get("name").and_then(Json::as_str).unwrap_or("");
        let sample = if is_audio {
            load_audio_layer_sample(path.unwrap(), name, args)?
        } else {
            generated_layer_sample(
                model_opt.unwrap(),
                preset,
                if name.is_empty() { None } else { Some(name) },
                args,
            )?
        };
        let mut next = self.module.clone();
        let ins = next
            .instruments
            .get_mut(slot - 1)
            .ok_or_else(|| "instrument slot out of range".to_string())?;
        let mut converted_legacy = false;
        if ins.sid.is_some() {
            converted_legacy = convert_legacy_sid_to_layer(&mut next, slot);
        }
        let ins = next.instruments.get_mut(slot - 1).unwrap();
        if ins.samples.len() >= MAX_SAMPLES_PER_INSTRUMENT {
            return Err(format!(
                "instrument {slot} already has {MAX_SAMPLES_PER_INSTRUMENT} layers"
            ));
        }
        let pos = args
            .get("layer")
            .or_else(|| args.get("layer_index"))
            .and_then(Json::as_usize)
            .unwrap_or(ins.samples.len())
            .min(ins.samples.len());
        let was_empty = ins.samples.is_empty();
        let layer_name = sample.name.clone();
        ins.samples.insert(pos, sample);
        if pos < ins.samples.len() - 1 {
            // Keep existing sample_map pointing at the same layers.
            for v in ins.sample_map.iter_mut() {
                if *v as usize >= pos {
                    *v = (*v).saturating_add(1);
                }
            }
        }
        if was_empty {
            ins.sample_map = [0; 96];
        }
        if ins.name.trim().is_empty() {
            ins.name = layer_name.chars().take(22).collect();
        }
        next.modified = true;
        let changed = true;
        if changed && !dry_run {
            let label = if converted_legacy {
                "AI: add layer (converted legacy SID)"
            } else {
                "AI: add layer"
            };
            self.push_undo(label);
            self.module = next;
        }
        if dry_run {
            return Ok(Json::obj(vec![
                ("slot", Json::int(slot as i64)),
                ("layer", Json::int(pos as i64)),
                (
                    "type",
                    Json::str(if is_audio {
                        "audio"
                    } else {
                        layer_type_name(model_opt.unwrap())
                    }),
                ),
                ("name", Json::str(&layer_name)),
                ("dry_run", Json::Bool(true)),
                ("changed", Json::Bool(true)),
            ]));
        }
        self.get_instrument(&Json::obj(vec![("slot", Json::int(slot as i64))]))
    }

    pub(crate) fn edit_layer(&mut self, args: &Json) -> Result<Json, String> {
        self.edit_layer_impl(args, false)
    }

    pub(crate) fn set_layer_type(&mut self, args: &Json) -> Result<Json, String> {
        self.edit_layer_impl(args, true)
    }

    fn edit_layer_impl(&mut self, args: &Json, require_type: bool) -> Result<Json, String> {
        let slot = parse_slot_arg(args)?;
        let layer = parse_layer_arg(args, None)?;
        let dry_run = args.get("dry_run").and_then(Json::as_bool).unwrap_or(false);
        let mut next = self.module.clone();
        let ins_pre = next
            .instruments
            .get(slot - 1)
            .ok_or_else(|| "instrument slot out of range".to_string())?;
        if layer >= ins_pre.samples.len() {
            return Err(format!(
                "instrument {slot} has no layer {layer} (has {} layer(s))",
                ins_pre.samples.len()
            ));
        }
        let type_raw = args
            .get("type")
            .or_else(|| args.get("new_type"))
            .or_else(|| args.get("layer_type"))
            .or_else(|| args.get("model").filter(|v| v.as_str().is_some()))
            .and_then(Json::as_str)
            .map(|s| s.to_string());
        if require_type && type_raw.is_none() {
            return Err("set_layer_type needs 'type' (synth, drum, fx, sid, acid or audio)".into());
        }
        let preset = args.get("preset").and_then(Json::as_str);
        let path = args.get("path").and_then(Json::as_str);
        let name = args.get("name").and_then(Json::as_str);
        let mut changed = false;
        if let Some(t) = type_raw.as_deref() {
            let old = ins_pre.samples[layer].clone();
            let new_type_audio =
                t.eq_ignore_ascii_case("audio") || t.eq_ignore_ascii_case("sample");
            let new_sample = if new_type_audio {
                let p = path.ok_or("changing to type:'audio' needs 'path'")?;
                let mut smp = load_audio_layer_sample(p, name.unwrap_or(&old.name), args)?;
                smp.volume = args
                    .get("volume")
                    .and_then(Json::as_u64)
                    .map(|v| v.min(64) as u8)
                    .unwrap_or(old.volume);
                smp.panning = args
                    .get("panning")
                    .and_then(Json::as_u64)
                    .map(|v| v.min(255) as u8)
                    .unwrap_or(old.panning);
                smp.finetune = args
                    .get("finetune")
                    .and_then(Json::as_i64)
                    .map(|v| v.clamp(-128, 127) as i8)
                    .unwrap_or(old.finetune);
                smp.rel_note = args
                    .get("relative_note")
                    .and_then(Json::as_i64)
                    .map(|v| v.clamp(-96, 95) as i8)
                    .unwrap_or(old.rel_note);
                smp
            } else {
                let model = parse_model_name(t)?;
                let mut smp =
                    generated_layer_sample(model, preset, name.or(Some(old.name.as_str())), args)?;
                smp.volume = args
                    .get("volume")
                    .and_then(Json::as_u64)
                    .map(|v| v.min(64) as u8)
                    .unwrap_or(old.volume);
                smp.panning = args
                    .get("panning")
                    .and_then(Json::as_u64)
                    .map(|v| v.min(255) as u8)
                    .unwrap_or(old.panning);
                smp.finetune = args
                    .get("finetune")
                    .and_then(Json::as_i64)
                    .map(|v| v.clamp(-128, 127) as i8)
                    .unwrap_or(old.finetune);
                smp.rel_note = args
                    .get("relative_note")
                    .and_then(Json::as_i64)
                    .map(|v| v.clamp(-96, 95) as i8)
                    .unwrap_or(old.rel_note);
                smp
            };
            next.instruments[slot - 1].samples[layer] = new_sample;
            changed = true;
        } else {
            // Edit existing layer type/parameters.
            let smp = next.instruments[slot - 1].samples[layer].clone();
            if let Some(gen) = smp.generator.as_deref() {
                let model = gen.model;
                let mut params = (*gen).clone();
                let mut gen_dirty = false;
                if let Some(p) = preset {
                    let pi = find_preset_for_model(Some(model), p)?;
                    params = preset_params(pi);
                    params.model = model;
                    gen_dirty = true;
                }
                if apply_sound_lab_fields(&mut params, args)? {
                    gen_dirty = true;
                }
                let mut new_smp = if gen_dirty {
                    rebuild_generated_sample(params, &smp)
                } else {
                    smp.clone()
                };
                if let Some(n) = name {
                    new_smp.name = n.chars().take(22).collect();
                    changed = true;
                }
                if let Some(v) = args.get("volume").and_then(Json::as_u64) {
                    new_smp.volume = v.min(64) as u8;
                    changed = true;
                }
                if let Some(v) = args.get("panning").and_then(Json::as_u64) {
                    new_smp.panning = v.min(255) as u8;
                    changed = true;
                }
                if let Some(v) = args.get("finetune").and_then(Json::as_i64) {
                    new_smp.finetune = v.clamp(-128, 127) as i8;
                    changed = true;
                }
                if let Some(v) = args.get("relative_note").and_then(Json::as_i64) {
                    new_smp.rel_note = v.clamp(-96, 95) as i8;
                    changed = true;
                }
                if gen_dirty {
                    changed = true;
                }
                next.instruments[slot - 1].samples[layer] = new_smp;
            } else {
                if has_sound_lab_fields(args) || preset.is_some() {
                    return Err(format!(
                        "layer {layer} is an audio layer; use edit_sample to edit its PCM, or pass type:'synth'/'drum'/'fx'/'sid'/'acid' to convert it"
                    ));
                }
                let smp = &mut next.instruments[slot - 1].samples[layer];
                if let Some(n) = name {
                    smp.name = n.chars().take(22).collect();
                    changed = true;
                }
                if let Some(v) = args.get("volume").and_then(Json::as_u64) {
                    smp.volume = v.min(64) as u8;
                    changed = true;
                }
                if let Some(v) = args.get("panning").and_then(Json::as_u64) {
                    smp.panning = v.min(255) as u8;
                    changed = true;
                }
                if let Some(v) = args.get("finetune").and_then(Json::as_i64) {
                    smp.finetune = v.clamp(-128, 127) as i8;
                    changed = true;
                }
                if let Some(v) = args.get("relative_note").and_then(Json::as_i64) {
                    smp.rel_note = v.clamp(-96, 95) as i8;
                    changed = true;
                }
            }
            // Loop / sample metadata edits apply to any layer.
            let smp = &mut next.instruments[slot - 1].samples[layer];
            if let Some(lm) = args.get("loop_mode").and_then(Json::as_str) {
                let lt = match lm.trim().to_ascii_lowercase().as_str() {
                    "none" | "off" => LoopType::None,
                    "forward" | "fwd" | "loop" => LoopType::Forward,
                    "pingpong" | "bidi" | "ping-pong" => LoopType::PingPong,
                    other => return Err(format!("invalid loop_mode '{other}'")),
                };
                smp.loop_type = lt;
                changed = true;
            }
            let frames = smp.frames();
            if let Some(v) = args.get("loop_start").and_then(Json::as_usize) {
                smp.loop_start = v.min(frames.saturating_sub(1)) as u32;
                changed = true;
            }
            if let Some(v) = args.get("loop_length").and_then(Json::as_usize) {
                smp.loop_length = v.min(frames.saturating_sub(smp.loop_start as usize)) as u32;
                changed = true;
            }
            if smp.loop_type != LoopType::None && smp.loop_length < 2 {
                smp.loop_type = LoopType::None;
                smp.loop_start = 0;
                smp.loop_length = 0;
            }
        }
        if let Some(n) = name {
            next.instruments[slot - 1].samples[layer].name = n.chars().take(22).collect();
            changed = true;
        }
        if !changed {
            return self.get_instrument(&Json::obj(vec![("slot", Json::int(slot as i64))]));
        }
        next.modified = true;
        if !dry_run {
            let label = if require_type {
                "AI: set layer type"
            } else {
                "AI: edit layer"
            };
            self.push_undo(label);
            self.module = next;
        }
        if dry_run {
            return Ok(Json::obj(vec![
                ("slot", Json::int(slot as i64)),
                ("layer", Json::int(layer as i64)),
                ("changed", Json::Bool(true)),
                ("dry_run", Json::Bool(true)),
            ]));
        }
        self.get_instrument(&Json::obj(vec![("slot", Json::int(slot as i64))]))
    }

    pub(crate) fn remove_layer(&mut self, args: &Json) -> Result<Json, String> {
        let slot = parse_slot_arg(args)?;
        let layer = parse_layer_arg(args, None)?;
        let dry_run = args.get("dry_run").and_then(Json::as_bool).unwrap_or(false);
        let ins_len = self.module.instruments[slot - 1].samples.len();
        if layer >= ins_len {
            return Err(format!(
                "instrument {slot} has no layer {layer} (has {ins_len} layer(s))"
            ));
        }
        if dry_run {
            return Ok(Json::obj(vec![
                ("slot", Json::int(slot as i64)),
                ("removed_layer", Json::int(layer as i64)),
                ("remaining_layers", Json::int((ins_len - 1) as i64)),
                ("changed", Json::Bool(true)),
                ("dry_run", Json::Bool(true)),
            ]));
        }
        self.push_undo("AI: remove layer");
        let ins = &mut self.module.instruments[slot - 1];
        ins.remove_sample(layer);
        self.module.modified = true;
        self.get_instrument(&Json::obj(vec![("slot", Json::int(slot as i64))]))
    }

    /// Higher-level effect recipes: arpeggio, vibrato, pitch slide, and
    /// filter/PWM automation curves.
    pub(crate) fn apply_motion_recipe(&mut self, args: &Json) -> Result<Json, String> {
        let recipe = args
            .get("recipe")
            .or_else(|| args.get("type"))
            .or_else(|| args.get("kind"))
            .and_then(Json::as_str)
            .ok_or("missing 'recipe' (arpeggio, vibrato, pitch_slide, filter_curve, pwm_curve)")?
            .trim()
            .to_ascii_lowercase()
            .replace('-', "_");
        let dry_run = args.get("dry_run").and_then(Json::as_bool).unwrap_or(false);
        match recipe.as_str() {
            "arpeggio" | "arp" => {
                let pat_idx = args
                    .get("pattern")
                    .and_then(Json::as_usize)
                    .unwrap_or_else(|| self.module.pattern_for_order(0));
                if pat_idx >= self.module.patterns.len() {
                    return Err(format!("pattern {pat_idx} not found"));
                }
                let channels = self.module.channels.min(MAX_CHANNELS);
                let pat_rows = self.module.patterns[pat_idx].rows;
                let row_start = args.get("row_start").and_then(Json::as_usize).unwrap_or(0).min(pat_rows);
                let row_end = args.get("row_end").and_then(Json::as_usize).unwrap_or(pat_rows).clamp(row_start, pat_rows);
                let chs: Vec<usize> = match args.get("ch").and_then(Json::as_usize) {
                    Some(c) => {
                        if c >= channels {
                            return Err("channel out of range".into());
                        }
                        vec![c]
                    }
                    None => (0..channels).collect(),
                };
                let intervals: Vec<u8> = if let Some(arr) = args.get("intervals").and_then(Json::as_array) {
                    arr.iter()
                        .map(|v| v.as_u64().unwrap_or(0).min(15) as u8)
                        .collect()
                } else {
                    match args
                        .get("chord")
                        .and_then(Json::as_str)
                        .unwrap_or("major")
                        .trim()
                        .to_ascii_lowercase()
                        .as_str()
                    {
                        "major" | "maj" | "triad" => vec![0, 4, 7],
                        "minor" | "min" | "m" => vec![0, 3, 7],
                        "sus2" => vec![0, 2, 7],
                        "sus4" | "sus" => vec![0, 5, 7],
                        "dim" | "diminished" => vec![0, 3, 6],
                        "aug" | "augmented" => vec![0, 4, 8],
                        "maj7" => vec![0, 4, 7, 11],
                        "min7" | "m7" => vec![0, 3, 7, 10],
                        "dom7" | "7" => vec![0, 4, 7, 10],
                        other => {
                            return Err(format!(
                                "unknown arpeggio chord '{other}' (use major, minor, sus2, sus4, dim, aug, maj7, min7, dom7 or intervals)"
                            ))
                        }
                    }
                };
                if intervals.len() < 3 {
                    return Err("arpeggio needs at least 3 chord intervals (root, x, y)".into());
                }
                let x = intervals[1].min(15);
                let y = intervals[2].min(15);
                let param = (x << 4) | y;
                let force = args.get("force").and_then(Json::as_bool).unwrap_or(true);
                let before = self.module.patterns[pat_idx].clone();
                let mut pat = before.clone();
                let ch_count = self.module.channels;
                let mut affected = 0usize;
                for r in row_start..row_end {
                    for &ch in &chs {
                        if let Some(cell) = pat.get_mut(r, ch, ch_count) {
                            if cell.note == 0 || cell.note >= crate::model::NOTE_OFF {
                                continue;
                            }
                            if !force && !(cell.effect == 0 && cell.param == 0) {
                                continue;
                            }
                            cell.effect = crate::model::FX_ARPEGGIO;
                            cell.param = param;
                            affected += 1;
                        }
                    }
                }
                let changed = pat != before && !dry_run && affected > 0;
                if changed {
                    self.push_undo("AI: arpeggio recipe");
                    self.module.patterns[pat_idx] = pat;
                    self.module.modified = true;
                }
                Ok(Json::obj(vec![
                    ("recipe", Json::str("arpeggio")),
                    ("pattern", Json::int(pat_idx as i64)),
                    ("intervals", Json::Array(intervals.iter().map(|&v| Json::int(v as i64)).collect())),
                    ("param", Json::str(format!("0x{param:02X}"))),
                    ("affected", Json::int(affected as i64)),
                    ("changed", Json::Bool(changed)),
                    ("dry_run", Json::Bool(dry_run)),
                ]))
            }
            "vibrato" | "vib" => {
                let pat_idx = args
                    .get("pattern")
                    .and_then(Json::as_usize)
                    .unwrap_or_else(|| self.module.pattern_for_order(0));
                if pat_idx >= self.module.patterns.len() {
                    return Err(format!("pattern {pat_idx} not found"));
                }
                let channels = self.module.channels.min(MAX_CHANNELS);
                let pat_rows = self.module.patterns[pat_idx].rows;
                let row_start = args.get("row_start").and_then(Json::as_usize).unwrap_or(0).min(pat_rows);
                let row_end = args.get("row_end").and_then(Json::as_usize).unwrap_or(pat_rows).clamp(row_start, pat_rows);
                let chs: Vec<usize> = match args.get("ch").and_then(Json::as_usize) {
                    Some(c) => {
                        if c >= channels {
                            return Err("channel out of range".into());
                        }
                        vec![c]
                    }
                    None => (0..channels).collect(),
                };
                let speed = args.get("speed").and_then(Json::as_u64).unwrap_or(4).min(15) as u8;
                let depth = args.get("depth").and_then(Json::as_u64).unwrap_or(4).min(15) as u8;
                let param = (speed << 4) | depth;
                let force = args.get("force").and_then(Json::as_bool).unwrap_or(true);
                let before = self.module.patterns[pat_idx].clone();
                let mut pat = before.clone();
                let ch_count = self.module.channels;
                let mut affected = 0usize;
                for r in row_start..row_end {
                    for &ch in &chs {
                        if let Some(cell) = pat.get_mut(r, ch, ch_count) {
                            if cell.note == 0 || cell.note >= crate::model::NOTE_OFF {
                                continue;
                            }
                            if !force && !(cell.effect == 0 && cell.param == 0) {
                                continue;
                            }
                            cell.effect = crate::model::FX_VIBRATO;
                            cell.param = param;
                            affected += 1;
                        }
                    }
                }
                let changed = pat != before && !dry_run && affected > 0;
                if changed {
                    self.push_undo("AI: vibrato recipe");
                    self.module.patterns[pat_idx] = pat;
                    self.module.modified = true;
                }
                Ok(Json::obj(vec![
                    ("recipe", Json::str("vibrato")),
                    ("pattern", Json::int(pat_idx as i64)),
                    ("speed", Json::int(speed as i64)),
                    ("depth", Json::int(depth as i64)),
                    ("param", Json::str(format!("0x{param:02X}"))),
                    ("affected", Json::int(affected as i64)),
                    ("changed", Json::Bool(changed)),
                    ("dry_run", Json::Bool(dry_run)),
                ]))
            }
            "pitch_slide" | "slide" | "porta" => {
                let pat_idx = args
                    .get("pattern")
                    .and_then(Json::as_usize)
                    .unwrap_or_else(|| self.module.pattern_for_order(0));
                if pat_idx >= self.module.patterns.len() {
                    return Err(format!("pattern {pat_idx} not found"));
                }
                let channels = self.module.channels.min(MAX_CHANNELS);
                let pat_rows = self.module.patterns[pat_idx].rows;
                let row_start = args.get("row_start").and_then(Json::as_usize).unwrap_or(0).min(pat_rows);
                let row_end = args.get("row_end").and_then(Json::as_usize).unwrap_or(pat_rows).clamp(row_start, pat_rows);
                let chs: Vec<usize> = match args.get("ch").and_then(Json::as_usize) {
                    Some(c) => {
                        if c >= channels {
                            return Err("channel out of range".into());
                        }
                        vec![c]
                    }
                    None => (0..channels).collect(),
                };
                let direction = args
                    .get("direction")
                    .and_then(Json::as_str)
                    .unwrap_or("up")
                    .trim()
                    .to_ascii_lowercase();
                let up = match direction.as_str() {
                    "up" | "rise" | "+" => true,
                    "down" | "fall" | "-" => false,
                    other => return Err(format!("unknown pitch slide direction '{other}' (use up or down)")),
                };
                let speed = args.get("speed").and_then(Json::as_u64).unwrap_or(8).clamp(1, 255) as u8;
                let tone = args
                    .get("style")
                    .or_else(|| args.get("mode"))
                    .and_then(Json::as_str)
                    .is_some_and(|s| s.eq_ignore_ascii_case("tone"));
                let force = args.get("force").and_then(Json::as_bool).unwrap_or(true);
                let before = self.module.patterns[pat_idx].clone();
                let mut pat = before.clone();
                let ch_count = self.module.channels;
                let mut affected = 0usize;
                let mut seen_in_pass = vec![false; channels];
                for r in row_start..row_end {
                    for &ch in &chs {
                        if let Some(cell) = pat.get_mut(r, ch, ch_count) {
                            if cell.note == 0 || cell.note >= crate::model::NOTE_OFF {
                                continue;
                            }
                            if !force && !(cell.effect == 0 && cell.param == 0) {
                                continue;
                            }
                            if tone {
                                if seen_in_pass[ch] {
                                    cell.effect = crate::model::FX_TONE_PORTA;
                                    cell.param = speed;
                                    affected += 1;
                                }
                                seen_in_pass[ch] = true;
                            } else {
                                cell.effect = if up {
                                    crate::model::FX_PORTA_UP
                                } else {
                                    crate::model::FX_PORTA_DOWN
                                };
                                cell.param = speed;
                                affected += 1;
                            }
                        }
                    }
                }
                let changed = pat != before && !dry_run && affected > 0;
                if changed {
                    self.push_undo("AI: pitch slide recipe");
                    self.module.patterns[pat_idx] = pat;
                    self.module.modified = true;
                }
                Ok(Json::obj(vec![
                    ("recipe", Json::str(if tone { "tone_portamento" } else { "pitch_slide" })),
                    ("pattern", Json::int(pat_idx as i64)),
                    ("direction", Json::str(if up { "up" } else { "down" })),
                    ("speed", Json::int(speed as i64)),
                    ("affected", Json::int(affected as i64)),
                    ("changed", Json::Bool(changed)),
                    ("dry_run", Json::Bool(dry_run)),
                ]))
            }
            "filter_curve" | "pwm_curve" | "automation_curve" => {
                let param = if recipe == "pwm_curve" {
                    AutomationParam::Pwm
                } else {
                    AutomationParam::Filter
                };
                let pat_idx = args
                    .get("pattern")
                    .and_then(Json::as_usize)
                    .unwrap_or_else(|| self.module.pattern_for_order(0));
                if pat_idx >= self.module.patterns.len() {
                    return Err(format!("pattern {pat_idx} not found"));
                }
                let channels = self.module.channels.min(MAX_CHANNELS);
                let ch = match args.get("ch").or_else(|| args.get("channel")) {
                    Some(v) => {
                        let c = v.as_usize().ok_or("'ch' must be 0-based channel")?;
                        if c >= channels {
                            return Err(format!("channel {c} out of range (song has {channels})"));
                        }
                        c
                    }
                    None => 0,
                };
                let pat_rows = self.module.patterns[pat_idx].rows;
                let row_start = args.get("row_start").and_then(Json::as_usize).unwrap_or(0).min(pat_rows);
                let row_end = args.get("row_end").and_then(Json::as_usize).unwrap_or(pat_rows).clamp(row_start, pat_rows);
                if row_end <= row_start {
                    return Err("curve row range is empty".into());
                }
                let shape = args
                    .get("shape")
                    .or_else(|| args.get("curve"))
                    .and_then(Json::as_str)
                    .unwrap_or("sine")
                    .trim()
                    .to_ascii_lowercase()
                    .replace('-', "_");
                let cycles = args.get("cycles").and_then(Json::as_f64).unwrap_or(1.0).clamp(0.1, 32.0);
                let (def_lo, def_hi) = if param == AutomationParam::Pwm {
                    (20.0, 80.0)
                } else {
                    (25.0, 100.0)
                };
                let lo = args.get("low").and_then(Json::as_f64).unwrap_or(def_lo).clamp(0.0, 100.0);
                let hi = args.get("high").and_then(Json::as_f64).unwrap_or(def_hi).clamp(0.0, 100.0);
                let step_rows = args.get("step_rows").and_then(Json::as_usize).unwrap_or(2).max(1);
                let base_song_row = if args.get("absolute_rows").and_then(Json::as_bool).unwrap_or(false) {
                    0u64
                } else {
                    self.module.first_song_row_of_pattern(pat_idx)
                };
                let span = (row_end - row_start) as f64;
                let step_count = (row_end - row_start).div_ceil(step_rows);
                if step_count + 1 > MAX_AUTOMATION_POINTS {
                    return Err(format!(
                        "curve would need {} points (limit {MAX_AUTOMATION_POINTS}); increase step_rows",
                        step_count + 1
                    ));
                }
                let value_at = |phase: f64| -> f64 {
                    let p = phase.rem_euclid(1.0);
                    let frac = match shape.as_str() {
                        "triangle" | "tri" => 1.0 - (2.0 * p - 1.0).abs(),
                        "saw_up" | "saw" | "ramp_up" | "rise" => p,
                        "saw_down" | "ramp_down" | "fall" => 1.0 - p,
                        "square" | "pulse" | "gate" => {
                            if p < 0.5 {
                                1.0
                            } else {
                                0.0
                            }
                        }
                        "steps" | "stair" => (p * 4.0).floor() / 4.0,
                        "random" => 0.5,
                        _ => 0.5 - 0.5 * (p * std::f64::consts::TAU).cos(),
                    };
                    lo + (hi - lo) * frac
                };
                let mut rng = SeededRng::new(args.get("seed").and_then(Json::as_u64).unwrap_or(1));
                let mut points: Vec<AutomationPoint> = Vec::new();
                let mut off = 0usize;
                while off <= (row_end - row_start) {
                    let phase = if shape == "random" {
                        rng.next_f32() as f64
                    } else {
                        (off as f64 / span.max(1.0)) * cycles
                    };
                    let val = value_at(phase).round().clamp(0.0, 100.0) as u8;
                    points.push(AutomationPoint {
                        row: (base_song_row + (row_start + off) as u64).min(u32::MAX as u64) as u32,
                        value: val,
                    });
                    off += step_rows;
                }
                // Ensure final point at row_end-1.
                let last_row = (base_song_row + (row_end - 1) as u64).min(u32::MAX as u64) as u32;
                if points.last().map(|p| p.row) != Some(last_row) {
                    let phase = if shape == "random" {
                        rng.next_f32() as f64
                    } else {
                        cycles
                    };
                    points.push(AutomationPoint {
                        row: last_row,
                        value: value_at(phase).round().clamp(0.0, 100.0) as u8,
                    });
                }
                let before = self.module.clone();
                let mut next = self.module.clone();
                next.automation
                    .retain(|l| !(l.channel == ch as u8 && l.param == param));
                if next.automation.len() >= MAX_AUTOMATION_LANES {
                    return Err(format!("automation lane limit reached ({MAX_AUTOMATION_LANES})"));
                }
                let lane = AutomationLane {
                    channel: ch as u8,
                    param,
                    points,
                }
                .sanitized();
                let point_count = lane.points.len();
                next.automation.push(lane);
                next.sanitize();
                let changed = next.automation != before.automation;
                if changed && !dry_run {
                    self.push_undo("AI: automation curve");
                    next.modified = true;
                    self.module = next;
                }
                Ok(Json::obj(vec![
                    ("recipe", Json::str(recipe)),
                    ("param", Json::str(param.label())),
                    ("ch", Json::int(ch as i64)),
                    ("pattern", Json::int(pat_idx as i64)),
                    ("rows", Json::int((row_end - row_start) as i64)),
                    (
                        "song_rows",
                        Json::int((base_song_row + row_start as u64) as i64),
                    ),
                    ("shape", Json::str(shape)),
                    ("cycles", Json::Number(round2(cycles))),
                    ("low", Json::int(lo.round() as i64)),
                    ("high", Json::int(hi.round() as i64)),
                    ("point_count", Json::int(point_count as i64)),
                    ("changed", Json::Bool(changed && !dry_run)),
                    ("dry_run", Json::Bool(dry_run)),
                ]))
            }
            other => Err(format!(
                "unknown motion recipe '{other}' (use arpeggio, vibrato, pitch_slide, filter_curve or pwm_curve)"
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::agent_api::AgentSession;
    use crate::json::Json;
    use crate::model::{AutomationParam, FX_ARPEGGIO, FX_PORTA_DOWN, FX_VIBRATO};

    fn parse(s: &str) -> Json {
        Json::parse(s).unwrap()
    }

    fn call(s: &mut AgentSession, name: &str, args: &str) -> Json {
        s.call_tool(name, &parse(args)).unwrap()
    }

    fn layer(ins: &Json, idx: usize) -> &Json {
        &ins.get("layers").unwrap().as_array().unwrap()[idx]
    }

    #[test]
    fn mixed_layer_operations_full_params_and_timbre() {
        let mut s = AgentSession::from_new_song(8);
        let depth0 = s.undo_depth();
        let ins = call(
            &mut s,
            "add_layer",
            r#"{
                "slot":1,"type":"synth","preset":"Saw Bass","name":"Bass",
                "params":{"synth":{"brightness":12,"pulse_width":30,"attack_ms":10,"sub_mix":20,"pitch_start":-12,"pitch_end":7,"pitch_time_ms":80}},
                "seed":321,"volume":50,"panning":100
            }"#,
        );
        assert_eq!(s.undo_depth(), depth0 + 1);
        assert_eq!(ins.get("layers").unwrap().as_array().unwrap().len(), 1);
        let l0 = layer(&ins, 0);
        assert_eq!(l0.get("name").unwrap().as_str(), Some("Bass"));
        assert_eq!(l0.get("model").unwrap().as_str(), Some("Synth"));
        assert_eq!(l0.get("volume").unwrap().as_i64(), Some(50));
        assert_eq!(l0.get("panning").unwrap().as_i64(), Some(100));
        let p = l0.get("params").unwrap();
        assert_eq!(p.get("seed").unwrap().as_i64(), Some(321));
        let synth = p.get("synth").unwrap();
        assert_eq!(synth.get("brightness").unwrap().as_i64(), Some(12));
        assert_eq!(synth.get("pulse_width").unwrap().as_i64(), Some(30));
        assert_eq!(synth.get("attack_ms").unwrap().as_i64(), Some(10));
        assert_eq!(synth.get("pitch_start").unwrap().as_i64(), Some(-12));
        assert!(l0.get("frames").unwrap().as_i64().unwrap() > 0);

        // dry_run add is validated and reported without changing layers or undo.
        let dry = call(
            &mut s,
            "add_layer",
            r#"{"slot":1,"type":"drum","preset":"Kick","name":"Tmp","dry_run":true}"#,
        );
        assert_eq!(dry.get("dry_run").unwrap().as_bool(), Some(true));
        assert_eq!(dry.get("changed").unwrap().as_bool(), Some(true));
        assert_eq!(s.undo_depth(), depth0 + 1);
        assert_eq!(s.module.instruments[0].samples.len(), 1);

        // Append a SID layer, then edit both layers by index.
        call(
            &mut s,
            "add_layer",
            r#"{"slot":1,"type":"sid","preset":"SID Lead","name":"Lead"}"#,
        );
        assert_eq!(s.module.instruments[0].samples.len(), 2);
        let edited = call(
            &mut s,
            "edit_layer",
            r#"{"slot":1,"layer":0,"name":"Bass2","volume":44,"panning":80,"params":{"synth":{"brightness":15,"attack_ms":35}}}"#,
        );
        let l0 = layer(&edited, 0);
        assert_eq!(l0.get("name").unwrap().as_str(), Some("Bass2"));
        assert_eq!(l0.get("volume").unwrap().as_i64(), Some(44));
        assert_eq!(l0.get("panning").unwrap().as_i64(), Some(80));
        assert_eq!(
            l0.get("params")
                .unwrap()
                .get("synth")
                .unwrap()
                .get("brightness")
                .unwrap()
                .as_i64(),
            Some(15)
        );
        assert_eq!(
            l0.get("params")
                .unwrap()
                .get("synth")
                .unwrap()
                .get("attack_ms")
                .unwrap()
                .as_i64(),
            Some(35)
        );

        // set_sid_patch targets a SID generator layer and full SID fields.
        let sid = call(
            &mut s,
            "set_sid_patch",
            r#"{"slot":1,"layer":1,"waveform":5,"cutoff":900,"pwm_depth":40,"legato":true,"mod_pitch":7,"ring_mod":true}"#,
        );
        assert_eq!(sid.get("layer").unwrap().as_i64(), Some(1));
        let sp = layer(&sid, 1).get("params").unwrap().get("sid").unwrap();
        assert_eq!(sp.get("waveform").unwrap().as_i64(), Some(5));
        assert_eq!(sp.get("cutoff").unwrap().as_i64(), Some(900));
        assert_eq!(sp.get("pwm_depth").unwrap().as_i64(), Some(40));
        assert_eq!(sp.get("legato").unwrap().as_bool(), Some(true));
        assert_eq!(sp.get("mod_pitch").unwrap().as_i64(), Some(7));
        assert_eq!(sp.get("ring_mod").unwrap().as_bool(), Some(true));

        // set_sid_patch without layer also finds the first SID layer.
        let sid_auto = call(&mut s, "set_sid_patch", r#"{"slot":1,"attack":3}"#);
        assert_eq!(sid_auto.get("layer").unwrap().as_i64(), Some(1));
        assert_eq!(
            layer(&sid_auto, 1)
                .get("params")
                .unwrap()
                .get("sid")
                .unwrap()
                .get("attack")
                .unwrap()
                .as_i64(),
            Some(3)
        );

        // set_instrument_params edits any layer with full nested fields + preset.
        let params = call(
            &mut s,
            "set_instrument_params",
            r#"{"slot":1,"layer":0,"params":{"synth":{"brightness":14,"decay_pct":55,"pitch_end":-5}},"seed":999,"volume":41,"layer_name":"Bass3"}"#,
        );
        assert_eq!(params.get("layer").unwrap().as_i64(), Some(0));
        let l0 = layer(&params, 0);
        assert_eq!(l0.get("name").unwrap().as_str(), Some("Bass3"));
        assert_eq!(l0.get("volume").unwrap().as_i64(), Some(41));
        assert_eq!(
            l0.get("params").unwrap().get("seed").unwrap().as_i64(),
            Some(999)
        );
        let synth = l0.get("params").unwrap().get("synth").unwrap();
        assert_eq!(synth.get("brightness").unwrap().as_i64(), Some(14));
        assert_eq!(synth.get("decay_pct").unwrap().as_i64(), Some(55));
        assert_eq!(synth.get("pitch_end").unwrap().as_i64(), Some(-5));
        let preset = call(
            &mut s,
            "set_instrument_params",
            r#"{"slot":1,"layer":0,"preset":"Synth Pluck"}"#,
        );
        assert!(layer(&preset, 0)
            .get("params")
            .unwrap()
            .get("synth")
            .is_some());

        // Isolated timbre analysis (note + pattern modes, read-only).
        let depth_before_timbre = s.undo_depth();
        let t = call(
            &mut s,
            "analyze_timbre",
            r#"{"slot":1,"note":"C-4","seconds":0.4}"#,
        );
        assert_eq!(t.get("mode").unwrap().as_str(), Some("note"));
        let m = t.get("params").unwrap();
        for key in [
            "peak",
            "rms",
            "attack_ms",
            "decay_ms",
            "spectral_centroid_hz",
            "spectral_flatness",
            "harmonic_ratio",
            "noise_ratio",
            "stereo_width",
            "bands",
            "character",
        ] {
            assert!(m.get(key).is_some(), "timbre missing {key}");
        }
        assert!(m.get("peak").unwrap().as_f64().unwrap() > 0.0);
        assert_eq!(m.get("bands").unwrap().as_array().unwrap().len(), 10);
        let t2 = call(
            &mut s,
            "analyze_instrument",
            r#"{"slot":1,"note":"C-4","seconds":0.4}"#,
        );
        assert_eq!(t.get("params"), t2.get("params"));
        call(
            &mut s,
            "write_track",
            r#"{"events":[{"row":0,"ch":0,"note":"C-4","ins":1,"length":8}]}"#,
        );
        let tp = call(
            &mut s,
            "analyze_timbre",
            r#"{"slot":1,"mode":"pattern","pattern":0,"ch":0,"seconds":0.4}"#,
        );
        assert_eq!(tp.get("mode").unwrap().as_str(), Some("pattern"));
        assert!(
            tp.get("params")
                .unwrap()
                .get("peak")
                .unwrap()
                .as_f64()
                .unwrap()
                > 0.0
        );
        assert_eq!(s.undo_depth(), depth_before_timbre + 1);

        // set_layer_type converts a layer while keeping metadata.
        let conv = call(
            &mut s,
            "set_layer_type",
            r#"{"slot":1,"layer":1,"type":"fx","preset":"Riser","volume":33}"#,
        );
        let l1 = layer(&conv, 1);
        assert_eq!(l1.get("model").unwrap().as_str(), Some("Fx"));
        assert_eq!(l1.get("volume").unwrap().as_i64(), Some(33));
        assert!(l1.get("params").unwrap().get("fx").is_some());

        // remove_layer dry_run then real, with sample_map remapping.
        s.module.instruments[0].sample_map[20] = 1;
        let depth = s.undo_depth();
        let rd = call(
            &mut s,
            "remove_layer",
            r#"{"slot":1,"layer":1,"dry_run":true}"#,
        );
        assert_eq!(rd.get("remaining_layers").unwrap().as_i64(), Some(1));
        assert_eq!(s.module.instruments[0].samples.len(), 2);
        assert_eq!(s.undo_depth(), depth);
        let rm = call(&mut s, "remove_layer", r#"{"slot":1,"layer":1}"#);
        assert_eq!(rm.get("sample_count").unwrap().as_i64(), Some(1));
        assert_eq!(s.undo_depth(), depth + 1);
        assert_eq!(s.module.instruments[0].sample_map[20], 0);
    }

    #[test]
    fn add_layer_accepts_audio_files_and_edit_layer_updates_metadata() {
        let mut s = AgentSession::from_new_song(4);
        let path = std::env::temp_dir().join(format!(
            "loomtrak-add-layer-{}-{}.wav",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let samples: Vec<f32> = (0..1024)
            .map(|i| (i as f32 / 1024.0 * std::f32::consts::TAU * 4.0).sin() * 0.5)
            .collect();
        crate::wav::write_wav_mono(&path, 22050, &samples).unwrap();
        let args = Json::obj(vec![
            ("slot", Json::int(1)),
            ("type", Json::str("audio")),
            ("path", Json::str(path.to_string_lossy())),
            ("name", Json::str("Top")),
            ("volume", Json::int(37)),
            ("loop_mode", Json::str("forward")),
            ("loop_start", Json::int(64)),
            ("loop_length", Json::int(512)),
        ]);
        let ins = s.call_tool("add_layer", &args).unwrap();
        let l0 = layer(&ins, 0);
        assert_eq!(l0.get("model").unwrap().as_str(), Some(""));
        assert_eq!(l0.get("name").unwrap().as_str(), Some("Top"));
        assert_eq!(l0.get("volume").unwrap().as_i64(), Some(37));
        assert_eq!(l0.get("loop_mode").unwrap().as_str(), Some("forward"));
        assert_eq!(l0.get("loop_start").unwrap().as_i64(), Some(64));
        let ed = Json::obj(vec![
            ("slot", Json::int(1)),
            ("layer", Json::int(0)),
            ("name", Json::str("Top2")),
            ("volume", Json::int(22)),
            ("panning", Json::int(200)),
            ("loop_mode", Json::str("none")),
        ]);
        let edited = s.call_tool("edit_layer", &ed).unwrap();
        let l0 = layer(&edited, 0);
        assert_eq!(l0.get("name").unwrap().as_str(), Some("Top2"));
        assert_eq!(l0.get("volume").unwrap().as_i64(), Some(22));
        assert_eq!(l0.get("panning").unwrap().as_i64(), Some(200));
        assert_eq!(l0.get("loop_mode").unwrap().as_str(), Some("none"));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn motion_recipes_write_fx_and_automation_curves() {
        let mut s = AgentSession::from_new_song(4);
        call(
            &mut s,
            "set_instrument_synth",
            r#"{"slot":1,"preset":"Saw Bass"}"#,
        );
        call(
            &mut s,
            "write_track",
            r#"{"events":[{"row":0,"ch":0,"note":"C-4","ins":1,"length":8},{"row":8,"ch":0,"note":"D-4","ins":1,"length":8}]}"#,
        );
        let arp = call(
            &mut s,
            "apply_motion_recipe",
            r#"{"recipe":"arpeggio","pattern":0,"ch":0,"row_start":0,"row_end":16,"chord":"major"}"#,
        );
        assert_eq!(arp.get("changed").unwrap().as_bool(), Some(true));
        assert_eq!(arp.get("affected").unwrap().as_i64(), Some(2));
        assert_eq!(arp.get("param").unwrap().as_str(), Some("0x47"));
        let pat = &s.module.patterns[0];
        assert_eq!(pat.get(0, 0, s.module.channels).effect, FX_ARPEGGIO);
        assert_eq!(pat.get(0, 0, s.module.channels).param, 0x47);

        let vib = call(
            &mut s,
            "apply_motion_recipe",
            r#"{"recipe":"vibrato","pattern":0,"ch":0,"row_start":0,"row_end":16,"speed":6,"depth":3}"#,
        );
        assert_eq!(vib.get("changed").unwrap().as_bool(), Some(true));
        assert_eq!(vib.get("param").unwrap().as_str(), Some("0x63"));
        assert_eq!(
            s.module.patterns[0].get(0, 0, s.module.channels).effect,
            FX_VIBRATO
        );

        let slide = call(
            &mut s,
            "apply_motion_recipe",
            r#"{"recipe":"pitch_slide","pattern":0,"ch":0,"row_start":0,"row_end":16,"direction":"down","speed":12}"#,
        );
        assert_eq!(slide.get("changed").unwrap().as_bool(), Some(true));
        assert_eq!(
            s.module.patterns[0].get(0, 0, s.module.channels).effect,
            FX_PORTA_DOWN
        );
        assert_eq!(s.module.patterns[0].get(0, 0, s.module.channels).param, 12);

        let depth = s.undo_depth();
        let curve = call(
            &mut s,
            "apply_motion_recipe",
            r#"{"recipe":"filter_curve","pattern":0,"ch":0,"row_start":0,"row_end":32,"shape":"triangle","cycles":1,"low":20,"high":80,"step_rows":4}"#,
        );
        assert_eq!(curve.get("changed").unwrap().as_bool(), Some(true));
        assert_eq!(curve.get("param").unwrap().as_str(), Some("FILTER"));
        assert_eq!(s.undo_depth(), depth + 1);
        let lane = s
            .module
            .automation
            .iter()
            .find(|l| l.channel == 0 && l.param == AutomationParam::Filter)
            .expect("filter automation lane");
        assert!(lane.points.len() >= 8);
        assert!(lane.points.iter().all(|p| (20..=80).contains(&p.value)));
        let pwm = call(
            &mut s,
            "apply_motion_recipe",
            r#"{"recipe":"pwm_curve","pattern":0,"ch":0,"row_start":0,"row_end":32,"shape":"sine","cycles":2,"low":30,"high":70,"step_rows":4}"#,
        );
        assert_eq!(pwm.get("changed").unwrap().as_bool(), Some(true));
        assert!(s
            .module
            .automation
            .iter()
            .any(|l| l.channel == 0 && l.param == AutomationParam::Pwm));
        let depth_dry = s.undo_depth();
        let lanes_before = s.module.automation.clone();
        let dry = call(
            &mut s,
            "apply_motion_recipe",
            r#"{"recipe":"filter_curve","pattern":0,"ch":0,"row_start":0,"row_end":32,"shape":"square","low":10,"high":90,"dry_run":true}"#,
        );
        assert_eq!(dry.get("dry_run").unwrap().as_bool(), Some(true));
        assert_eq!(dry.get("changed").unwrap().as_bool(), Some(false));
        assert_eq!(s.undo_depth(), depth_dry);
        assert_eq!(s.module.automation, lanes_before);
    }
}
