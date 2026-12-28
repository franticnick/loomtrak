//! Instrument/sound-design, export and undo tools for `AgentSession`:
//! Sound Lab/synth/LOOM3/SID parameter editing, sample import, Master FX,
//! WAV/MOD export and offline stereo rendering.

use std::path::PathBuf;

use crate::agent_api::{instrument_hex_label, parse_instrument_slot, AgentSession};
use crate::agent_tools_layers::{
    apply_sound_lab_fields, find_preset_for_model, generator_params_json, has_sound_lab_fields,
    rebuild_generated_sample,
};
use crate::engine::{Engine, MixSnapshot};
use crate::json::Json;
use crate::midi_export::{
    export_midi as write_midi, export_to_json, MidiExportOptions, MidiExportScope,
};
use crate::model::{Instrument, Module, MAX_CHANNELS, MAX_SAMPLES_PER_INSTRUMENT};
use crate::synth::{
    generate_sound, preset_count, preset_info, preset_params, SoundModel, SoundParams,
};
use crate::wav::WavStreamWriter;

impl AgentSession {
    pub(crate) fn set_instrument_synth(&mut self, args: &Json) -> Result<Json, String> {
        let slot = args.get("slot").and_then(parse_instrument_slot).ok_or(
            "missing/invalid 1-based 'slot' (decimal 1..=128 or UI hex like \"0D\" = slot 13)",
        )?;
        let preset_name = args
            .get("preset")
            .and_then(Json::as_str)
            .ok_or("missing 'preset' name")?;
        let pi = (0..preset_count())
            .find(|&i| preset_info(i).name.eq_ignore_ascii_case(preset_name))
            .ok_or_else(|| format!("unknown synth preset '{preset_name}'"))?;
        self.push_undo("AI: set instrument synth");
        let params = preset_params(pi);
        let info = preset_info(pi);
        let mut smp = generate_sound(&params, info.name);
        smp.generator = Some(Box::new(params));
        let mut ins = Instrument::default();
        ins.name = args
            .get("name")
            .and_then(Json::as_str)
            .unwrap_or(info.name)
            .chars()
            .take(22)
            .collect();
        ins.sample_map = [0; 96];
        ins.samples.push(smp);
        self.module.instruments[slot - 1] = ins;
        self.module.modified = true;
        Ok(Json::obj(vec![
            ("slot", Json::int(slot as i64)),
            ("preset", Json::str(info.name)),
        ]))
    }

    pub(crate) fn get_instrument(&self, args: &Json) -> Result<Json, String> {
        let slot = args.get("slot").and_then(parse_instrument_slot).ok_or(
            "missing/invalid 1-based 'slot' (decimal 1..=128 or UI hex like \"0D\" = slot 13)",
        )?;
        let ins = &self.module.instruments[slot - 1];
        let mut fields = vec![
            ("slot", Json::int(slot as i64)),
            ("slot_hex", Json::str(instrument_hex_label(slot))),
            ("name", Json::str(&ins.name)),
            ("fadeout", Json::int(ins.fadeout as i64)),
            ("sample_count", Json::int(ins.samples.len() as i64)),
            ("vol_env_enabled", Json::Bool(ins.vol_env.enabled())),
            ("pan_env_enabled", Json::Bool(ins.pan_env.enabled())),
        ];
        if let Some(smp) = ins.samples.first() {
            fields.push(("volume", Json::int(smp.volume as i64)));
            fields.push(("panning", Json::int(smp.panning as i64)));
            fields.push(("finetune", Json::int(smp.finetune as i64)));
            fields.push(("relative_note", Json::int(smp.rel_note as i64)));
            fields.push(("frames", Json::int(smp.frames() as i64)));
            fields.push(("channels", Json::int(smp.channels() as i64)));
            if let Some(gen) = smp.generator.as_deref() {
                fields.push(("model", Json::str(format!("{:?}", gen.model))));
                fields.push(("params", generator_params_json(gen)));
                if gen.model == crate::synth::SoundModel::Acid {
                    let a = &gen.acid;
                    fields.push((
                        "loom3",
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
                } else if gen.model == crate::synth::SoundModel::Synth {
                    fields.push((
                        "synth",
                        Json::obj(vec![
                            ("waveform", Json::int(gen.waveform as i64)),
                            ("looped", Json::Bool(gen.looped)),
                            ("brightness", Json::int(gen.brightness as i64)),
                            ("pulse_width", Json::int(gen.pulse_width as i64)),
                            ("sub_mix", Json::int(gen.sub_mix as i64)),
                            ("attack_ms", Json::int(gen.attack_ms as i64)),
                            ("decay_pct", Json::int(gen.decay_pct as i64)),
                            ("synth_length_ms", Json::int(gen.synth_length_ms as i64)),
                        ]),
                    ));
                } else if gen.model == crate::synth::SoundModel::Drum {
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
                } else if gen.model == crate::synth::SoundModel::Fx {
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
            }
        }
        if let Some(sid) = ins.sid.as_ref() {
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
                ]),
            ));
        }
        let layers_json: Vec<Json> = ins
            .samples
            .iter()
            .enumerate()
            .map(|(li, smp)| {
                let loop_mode = match smp.loop_type {
                    crate::model::LoopType::None => "none",
                    crate::model::LoopType::Forward => "forward",
                    crate::model::LoopType::PingPong => "pingpong",
                };
                let model = smp
                    .generator
                    .as_deref()
                    .map(|g| format!("{:?}", g.model))
                    .unwrap_or_default();
                let (peak_l, peak_r) = smp.data.peak_lr();
                let mut layer_fields = vec![
                    ("layer", Json::int(li as i64)),
                    ("name", Json::str(&smp.name)),
                    ("frames", Json::int(smp.frames() as i64)),
                    ("channels", Json::int(smp.channels() as i64)),
                    ("stereo", Json::Bool(smp.is_stereo())),
                    (
                        "peak_l",
                        Json::Number((peak_l as f64 * 1000.0).round() / 1000.0),
                    ),
                    (
                        "peak_r",
                        Json::Number((peak_r as f64 * 1000.0).round() / 1000.0),
                    ),
                    ("volume", Json::int(smp.volume as i64)),
                    ("panning", Json::int(smp.panning as i64)),
                    ("rel_note", Json::int(smp.rel_note as i64)),
                    ("finetune", Json::int(smp.finetune as i64)),
                    ("loop_mode", Json::str(loop_mode)),
                    ("loop_start", Json::int(smp.loop_start as i64)),
                    ("loop_length", Json::int(smp.loop_length as i64)),
                    ("model", Json::str(model)),
                ];
                if let Some(gen) = smp.generator.as_deref() {
                    layer_fields.push(("params", generator_params_json(gen)));
                }
                Json::obj(layer_fields)
            })
            .collect();
        fields.push(("layers", Json::Array(layers_json)));
        Ok(Json::obj(fields))
    }

    pub(crate) fn set_loom3_params(&mut self, args: &Json) -> Result<Json, String> {
        let slot = args.get("slot").and_then(parse_instrument_slot).ok_or(
            "missing/invalid 1-based 'slot' (decimal 1..=128 or UI hex like \"0D\" = slot 13)",
        )?;
        let wave_opt = if let Some(v) = args.get("waveform") {
            if let Some(s) = v.as_str() {
                match s.trim().to_ascii_lowercase().as_str() {
                    "saw" | "sawtooth" => Some(0u8),
                    "square" | "sq" => Some(1u8),
                    _ => {
                        return Err(format!(
                            "invalid LOOM3 waveform '{s}' (use 'saw' or 'square')"
                        ))
                    }
                }
            } else if let Some(n) = v.as_u64() {
                Some((n.min(1)) as u8)
            } else {
                return Err("'waveform' must be 'saw', 'square', 0, or 1".into());
            }
        } else {
            None
        };
        let is_acid = self.module.instruments[slot - 1]
            .samples
            .first()
            .and_then(|s| s.generator.as_deref())
            .is_some_and(|g| g.model == crate::synth::SoundModel::Acid);
        if !is_acid {
            return Err(format!(
                "instrument {slot} is not a LOOM3 ACID instrument (call create_loom3_acid first)"
            ));
        }
        self.push_undo("AI: tweak LOOM3 params");
        let ins = &mut self.module.instruments[slot - 1];
        let smp = &mut ins.samples[0];
        let (vol, pan, fine, rel, smp_name) = (
            smp.volume,
            smp.panning,
            smp.finetune,
            smp.rel_note,
            smp.name.clone(),
        );
        let mut params = *smp.generator.clone().unwrap();
        if let Some(w) = wave_opt {
            params.acid.waveform = w;
        }
        if let Some(v) = args.get("tuning").and_then(Json::as_i64) {
            params.acid.tuning = v.clamp(-24, 24) as i8;
        }
        if let Some(v) = args.get("cutoff").and_then(Json::as_u64) {
            params.acid.cutoff = v.min(100) as u8;
        }
        if let Some(v) = args.get("resonance").and_then(Json::as_u64) {
            params.acid.resonance = v.min(100) as u8;
        }
        if let Some(v) = args.get("env_mod").and_then(Json::as_u64) {
            params.acid.env_mod = v.min(100) as u8;
        }
        if let Some(v) = args.get("decay").and_then(Json::as_u64) {
            params.acid.decay = v.min(100) as u8;
        }
        if let Some(v) = args.get("accent").and_then(Json::as_u64) {
            params.acid.accent = v.min(100) as u8;
        }
        if let Some(v) = args.get("drive").and_then(Json::as_u64) {
            params.acid.drive = v.min(100) as u8;
        }
        if let Some(v) = args.get("pre_drive").and_then(Json::as_u64) {
            params.acid.pre_drive = v.min(100) as u8;
        }
        if let Some(v) = args.get("filter_attack").and_then(Json::as_u64) {
            params.acid.filter_attack = v.min(100) as u8;
        }
        if let Some(v) = args.get("amp_decay").and_then(Json::as_u64) {
            params.acid.amp_decay = v.min(100) as u8;
        }
        if let Some(v) = args.get("amp_release").and_then(Json::as_u64) {
            params.acid.amp_release = v.min(100) as u8;
        }
        if let Some(v) = args.get("slide_time").and_then(Json::as_u64) {
            params.acid.slide_time = v.min(100) as u8;
        }
        if let Some(v) = args.get("key_track").and_then(Json::as_u64) {
            params.acid.key_track = v.min(100) as u8;
        }
        if let Some(v) = args.get("accent_decay").and_then(Json::as_u64) {
            params.acid.accent_decay = v.min(100) as u8;
        }
        if let Some(v) = args.get("pulse_width").and_then(Json::as_u64) {
            params.acid.pulse_width = v.clamp(5, 95) as u8;
        }
        if let Some(v) = args.get("sub_level").and_then(Json::as_u64) {
            params.acid.sub_level = v.min(100) as u8;
        }
        let mut rebuilt = generate_sound(&params, &smp_name);
        rebuilt.volume = vol;
        rebuilt.panning = pan;
        rebuilt.finetune = fine;
        rebuilt.rel_note = rel;
        rebuilt.generator = Some(Box::new(params));
        *smp = rebuilt;
        self.module.modified = true;
        self.get_instrument(&Json::obj(vec![("slot", Json::int(slot as i64))]))
    }

    pub(crate) fn set_instrument_params(&mut self, args: &Json) -> Result<Json, String> {
        let slot = args.get("slot").and_then(parse_instrument_slot).ok_or(
            "missing/invalid 1-based 'slot' (decimal 1..=128 or UI hex like \"0D\" = slot 13)",
        )?;
        if self.module.instruments[slot - 1].samples.is_empty()
            && self.module.instruments[slot - 1].sid.is_none()
        {
            return Err(format!("instrument slot {slot} is empty"));
        }
        let requested_layer = match args.get("layer").or_else(|| args.get("layer_index")) {
            Some(v) => Some(
                v.as_usize()
                    .ok_or("'layer' must be a non-negative 0-based layer index")?,
            ),
            None => None,
        };
        {
            let ins = &self.module.instruments[slot - 1];
            if let Some(layer) = requested_layer {
                if layer >= ins.samples.len() {
                    return Err(format!(
                        "instrument {slot} has no layer {layer} (has {} layer(s))",
                        ins.samples.len()
                    ));
                }
            }
        }
        let layer_idx = requested_layer.unwrap_or(0);
        let pre_ins = &self.module.instruments[slot - 1];
        let has_target_layer = layer_idx < pre_ins.samples.len();
        let target_model = pre_ins
            .samples
            .get(layer_idx)
            .and_then(|s| s.generator.as_deref())
            .map(|g| g.model);
        let preset_arg = args.get("preset").and_then(Json::as_str);
        let preset_idx = if let Some(p) = preset_arg {
            let model = target_model.ok_or_else(|| {
                if has_target_layer {
                    format!(
                        "layer {layer_idx} is an audio layer; 'preset' only applies to synth/drum/fx/sid/acid layers"
                    )
                } else {
                    format!("instrument {slot} has no generated layer for preset '{p}'")
                }
            })?;
            Some(find_preset_for_model(Some(model), p)?)
        } else {
            None
        };
        if has_target_layer
            && target_model.is_none()
            && (has_sound_lab_fields(args) || preset_idx.is_some())
        {
            return Err(format!(
                "layer {layer_idx} is an audio layer; use edit_sample to edit its PCM, or pass type:'synth'/'drum'/'fx'/'sid'/'acid' via edit_layer to convert it"
            ));
        }
        if !has_target_layer && (has_sound_lab_fields(args) || preset_idx.is_some()) {
            return Err(format!(
                "instrument {slot} has no generated layer; use set_sid_patch for a legacy SID patch or add_layer to create a layer"
            ));
        }
        self.push_undo("AI: edit instrument params");
        let ins = &mut self.module.instruments[slot - 1];
        if let Some(name) = args.get("name").and_then(Json::as_str) {
            ins.name = name.chars().take(22).collect();
        }
        if let Some(v) = args.get("fadeout").and_then(Json::as_u64) {
            ins.fadeout = v.min(32_768) as u16;
        }
        if let Some(v) = args.get("vol_env_enabled").and_then(Json::as_bool) {
            if v {
                ins.vol_env.flags |= crate::model::EnvelopeFlag::On as u8;
            } else {
                ins.vol_env.flags &= !(crate::model::EnvelopeFlag::On as u8);
            }
        }
        if let Some(v) = args.get("pan_env_enabled").and_then(Json::as_bool) {
            if v {
                ins.pan_env.flags |= crate::model::EnvelopeFlag::On as u8;
            } else {
                ins.pan_env.flags &= !(crate::model::EnvelopeFlag::On as u8);
            }
        }
        if let Some(old) = ins.samples.get(layer_idx).cloned() {
            let mut new_smp = old.clone();
            if let Some(gen) = old.generator.as_deref() {
                let model = gen.model;
                let mut params = (*gen).clone();
                let mut gen_dirty = false;
                if let Some(pi) = preset_idx {
                    params = preset_params(pi);
                    params.model = model;
                    gen_dirty = true;
                }
                if apply_sound_lab_fields(&mut params, args)? {
                    gen_dirty = true;
                }
                if gen_dirty {
                    new_smp = rebuild_generated_sample(params, &old);
                }
            }
            if let Some(v) = args.get("volume").and_then(Json::as_u64) {
                new_smp.volume = v.min(64) as u8;
            }
            if let Some(v) = args.get("panning").and_then(Json::as_u64) {
                new_smp.panning = v.min(255) as u8;
            }
            if let Some(v) = args.get("finetune").and_then(Json::as_i64) {
                new_smp.finetune = v.clamp(-128, 127) as i8;
            }
            if let Some(v) = args.get("relative_note").and_then(Json::as_i64) {
                new_smp.rel_note = v.clamp(-96, 95) as i8;
            }
            if let Some(n) = args.get("layer_name").and_then(Json::as_str) {
                new_smp.name = n.chars().take(22).collect();
            }
            ins.samples[layer_idx] = new_smp;
        }
        self.module.modified = true;
        let out = self.get_instrument(&Json::obj(vec![("slot", Json::int(slot as i64))]))?;
        Ok(match requested_layer {
            Some(layer) => add_json_field(out, "layer", Json::int(layer as i64)),
            None => out,
        })
    }

    pub(crate) fn set_sid_patch(&mut self, args: &Json) -> Result<Json, String> {
        let slot = args.get("slot").and_then(parse_instrument_slot).ok_or(
            "missing/invalid 1-based 'slot' (decimal 1..=128 or UI hex like \"0D\" = slot 13)",
        )?;
        let requested_layer = match args.get("layer").or_else(|| args.get("layer_index")) {
            Some(v) => Some(
                v.as_usize()
                    .ok_or("'layer' must be a non-negative 0-based layer index")?,
            ),
            None => None,
        };
        let ins_pre = &self.module.instruments[slot - 1];
        if let Some(layer) = requested_layer {
            if layer >= ins_pre.samples.len() {
                return Err(format!(
                    "instrument {slot} has no layer {layer} (has {} layer(s))",
                    ins_pre.samples.len()
                ));
            }
        }
        // Choose the SID layer: explicit `layer`, otherwise a legacy SID patch,
        // otherwise the first SID generator layer (or create a legacy patch on
        // an empty slot to keep the original behavior).
        let layer_mode: Option<usize> = if let Some(layer) = requested_layer {
            let smp = &ins_pre.samples[layer];
            match smp.generator.as_deref() {
                Some(g) if g.model == SoundModel::Sid => Some(layer),
                Some(g) => {
                    return Err(format!(
                        "layer {layer} is a {} layer, not a SID layer (use edit_layer or add_layer type:'sid')",
                        format!("{:?}", g.model).to_ascii_lowercase()
                    ))
                }
                None => {
                    return Err(format!(
                        "layer {layer} is an audio layer, not a SID layer (use edit_layer type:'sid' to convert it)"
                    ))
                }
            }
        } else if ins_pre.sid.is_some() {
            None
        } else if let Some(pos) = ins_pre.samples.iter().position(|s| {
            s.generator
                .as_deref()
                .is_some_and(|g| g.model == SoundModel::Sid)
        }) {
            Some(pos)
        } else if ins_pre.samples.is_empty() {
            None
        } else {
            return Err(format!(
                "instrument {slot} has no SID layer; pass layer:<index> of a SID layer, or use add_layer type:'sid'"
            ));
        };
        if let Some(layer) = layer_mode {
            let smp = ins_pre.samples[layer].clone();
            let params = smp
                .generator
                .as_deref()
                .ok_or("selected layer is not a generated SID layer")?
                .clone();
            let mut next_params = params;
            let dirty = apply_sound_lab_fields(&mut next_params, args)?;
            if !dirty && args.get("name").is_none() {
                return self.get_instrument(&Json::obj(vec![("slot", Json::int(slot as i64))]));
            }
            self.push_undo("AI: edit SID patch");
            let ins = &mut self.module.instruments[slot - 1];
            if dirty {
                ins.samples[layer] = rebuild_generated_sample(next_params, &smp);
            }
            if let Some(name) = args.get("name").and_then(Json::as_str) {
                ins.name = name.chars().take(22).collect();
            }
            self.module.modified = true;
            let out = self.get_instrument(&Json::obj(vec![("slot", Json::int(slot as i64))]))?;
            return Ok(add_json_field(out, "layer", Json::int(layer as i64)));
        }
        self.push_undo("AI: edit SID patch");
        let ins = &mut self.module.instruments[slot - 1];
        let sid = ins.sid.unwrap_or_default();
        let mut params = SoundParams::defaults(SoundModel::Sid);
        params.sid = sid;
        apply_sound_lab_fields(&mut params, args)?;
        if let Some(name) = args.get("name").and_then(Json::as_str) {
            ins.name = name.chars().take(22).collect();
        } else if ins.name.is_empty() {
            ins.name = "SID Patch".into();
        }
        ins.sid = Some(params.sid);
        self.module.modified = true;
        self.get_instrument(&Json::obj(vec![("slot", Json::int(slot as i64))]))
    }

    pub(crate) fn import_sample(&mut self, args: &Json) -> Result<Json, String> {
        let slot = args.get("slot").and_then(parse_instrument_slot).ok_or(
            "missing/invalid 1-based 'slot' (decimal 1..=128 or UI hex like \"0D\" = slot 13)",
        )?;
        let path_str = args
            .get("path")
            .and_then(Json::as_str)
            .ok_or("missing 'path' (WAV, MP3 or FLAC file)")?;
        let path = PathBuf::from(path_str);
        if !path.is_file() {
            return Err(format!("audio file not found: {}", path.display()));
        }
        let audio = crate::audiofile::load_audio_file(&path).map_err(|e| e.to_string())?;
        let default_name = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Sample");
        let name: String = args
            .get("name")
            .and_then(Json::as_str)
            .unwrap_or(default_name)
            .chars()
            .take(22)
            .collect();
        let mut smp = crate::audiofile::audio_to_sample(&audio, &name);
        let frames = smp.frames();
        if let Some(lm) = args.get("loop_mode").and_then(Json::as_str) {
            let lt = match lm.trim().to_ascii_lowercase().as_str() {
                "none" | "off" => crate::model::LoopType::None,
                "forward" | "fwd" | "loop" => crate::model::LoopType::Forward,
                "pingpong" | "bidi" | "ping-pong" => crate::model::LoopType::PingPong,
                other => {
                    return Err(format!(
                        "invalid loop_mode '{other}' (use 'none', 'forward', or 'pingpong')"
                    ))
                }
            };
            smp.loop_type = lt;
            if !matches!(lt, crate::model::LoopType::None) && frames > 0 {
                let start = args
                    .get("loop_start")
                    .and_then(Json::as_u64)
                    .map(|v| (v as usize).min(frames.saturating_sub(1)))
                    .unwrap_or(0);
                let max_len = frames.saturating_sub(start);
                let len = args
                    .get("loop_length")
                    .and_then(Json::as_u64)
                    .map(|v| (v as usize).clamp(1, max_len.max(1)))
                    .unwrap_or(max_len);
                smp.loop_start = start as u32;
                smp.loop_length = len as u32;
            } else {
                smp.loop_start = 0;
                smp.loop_length = 0;
            }
        }
        if let Some(v) = args.get("volume").and_then(Json::as_u64) {
            smp.volume = v.min(64) as u8;
        }
        if let Some(v) = args.get("panning").and_then(Json::as_u64) {
            smp.panning = v.min(255) as u8;
        }
        let as_layer = args.get("layer").and_then(Json::as_bool).unwrap_or(false);
        let target = &self.module.instruments[slot - 1];
        if as_layer && !target.is_unused_slot() {
            if target.sid.is_some() && target.samples.is_empty() {
                return Err(format!(
                    "instrument {slot} holds a legacy SID patch; convert it to a layer first or import into an unused slot"
                ));
            }
            if target.samples.len() >= MAX_SAMPLES_PER_INSTRUMENT {
                return Err(format!(
                    "instrument {slot} already has the maximum of {MAX_SAMPLES_PER_INSTRUMENT} layers"
                ));
            }
        }
        self.push_undo("AI: import sample");
        let loop_mode = match smp.loop_type {
            crate::model::LoopType::None => "none",
            crate::model::LoopType::Forward => "forward",
            crate::model::LoopType::PingPong => "pingpong",
        };
        let (ls, ll, rel, fine) = (smp.loop_start, smp.loop_length, smp.rel_note, smp.finetune);
        let ins = &mut self.module.instruments[slot - 1];
        if as_layer && !ins.is_unused_slot() {
            let layer_idx = ins.add_sample(smp).ok_or_else(|| {
                format!(
                    "instrument {slot} already has the maximum of {MAX_SAMPLES_PER_INSTRUMENT} layers"
                )
            })?;
            if layer_idx == 0 {
                ins.sample_map = [0; 96];
            }
            if ins.name.is_empty() {
                ins.name = name.clone();
            }
        } else {
            let mut new_ins = Instrument::default();
            new_ins.name = name.clone();
            new_ins.sample_map = [0; 96];
            new_ins.samples.push(smp);
            *ins = new_ins;
        }
        self.module.modified = true;
        Ok(Json::obj(vec![
            ("slot", Json::int(slot as i64)),
            ("name", Json::str(name)),
            ("source", Json::str(path.to_string_lossy().to_string())),
            ("sample_rate", Json::int(audio.sample_rate as i64)),
            ("frames", Json::int(frames as i64)),
            ("loop_mode", Json::str(loop_mode)),
            ("loop_start", Json::int(ls as i64)),
            ("loop_length", Json::int(ll as i64)),
            ("rel_note", Json::int(rel as i64)),
            ("finetune", Json::int(fine as i64)),
        ]))
    }

    pub(crate) fn set_master_fx(&mut self, args: &Json) -> Result<Json, String> {
        self.push_undo("AI: set master FX");
        let fx = &mut self.module.master_fx;
        if let Some(v) = args.get("enabled").and_then(Json::as_bool) {
            fx.enabled = v;
        }
        if let Some(v) = args.get("drive_on").and_then(Json::as_bool) {
            fx.drive_on = v;
        }
        if let Some(v) = args.get("drive").and_then(Json::as_u64) {
            fx.drive = v as u8;
        }
        if let Some(v) = args.get("bits").and_then(Json::as_u64) {
            fx.bits = v as u8;
        }
        if let Some(v) = args.get("crush").and_then(Json::as_u64) {
            fx.crush = v as u8;
        }
        if let Some(v) = args.get("drive_tone").and_then(Json::as_u64) {
            fx.drive_tone = v as u8;
        }
        if let Some(v) = args.get("delay_on").and_then(Json::as_bool) {
            fx.delay_on = v;
        }
        if let Some(v) = args.get("delay_sync").and_then(Json::as_bool) {
            fx.delay_sync = v;
        }
        if let Some(v) = args.get("delay_div").and_then(Json::as_u64) {
            fx.delay_div = v as u8;
        }
        if let Some(v) = args.get("delay_ms").and_then(Json::as_u64) {
            fx.delay_ms = v as u16;
        }
        if let Some(v) = args.get("delay_fb").and_then(Json::as_u64) {
            fx.delay_fb = v as u8;
        }
        if let Some(v) = args.get("delay_tone").and_then(Json::as_u64) {
            fx.delay_tone = v as u8;
        }
        if let Some(v) = args.get("delay_mix").and_then(Json::as_u64) {
            fx.delay_mix = v as u8;
        }
        if let Some(v) = args.get("reverb_on").and_then(Json::as_bool) {
            fx.reverb_on = v;
        }
        if let Some(v) = args.get("reverb_size").and_then(Json::as_u64) {
            fx.reverb_size = v as u8;
        }
        if let Some(v) = args.get("reverb_damp").and_then(Json::as_u64) {
            fx.reverb_damp = v as u8;
        }
        if let Some(v) = args.get("reverb_predelay").and_then(Json::as_u64) {
            fx.reverb_predelay = v as u8;
        }
        if let Some(v) = args.get("reverb_mix").and_then(Json::as_u64) {
            fx.reverb_mix = v as u8;
        }
        *fx = fx.clamped();
        self.module.modified = true;
        Ok(self.get_master_fx())
    }

    pub(crate) fn export_wav(&self, args: &Json) -> Result<Json, String> {
        let path_str = args
            .get("path")
            .and_then(Json::as_str)
            .ok_or("missing 'path'")?;
        let path = PathBuf::from(path_str);
        let rate = args
            .get("rate")
            .and_then(Json::as_u64)
            .unwrap_or(44_100)
            .clamp(8_000, 96_000) as u32;
        let duration = args
            .get("duration")
            .and_then(Json::as_f64)
            .unwrap_or(30.0)
            .clamp(0.5, 600.0);
        let buf = render_module_with_mix(
            &self.module,
            &self.mix,
            self.limiter_enabled,
            self.limiter_ceiling_db,
            rate,
            duration,
        );
        let mut writer = WavStreamWriter::create(&path, rate).map_err(|e| e.to_string())?;
        writer.write_interleaved(&buf).map_err(|e| e.to_string())?;
        writer.finish().map_err(|e| e.to_string())?;
        Ok(Json::obj(vec![
            ("exported", Json::str(path.to_string_lossy().to_string())),
            ("frames", Json::int((buf.len() / 2) as i64)),
        ]))
    }

    pub(crate) fn export_mod(&self, args: &Json) -> Result<Json, String> {
        let path_str = args
            .get("path")
            .and_then(Json::as_str)
            .ok_or("missing 'path'")?;
        let path = PathBuf::from(path_str);
        crate::modfile::save_mod(&path, &self.module).map_err(|e| e.to_string())?;
        Ok(Json::obj(vec![(
            "exported",
            Json::str(path.to_string_lossy().to_string()),
        )]))
    }
}

fn add_json_field(mut value: Json, key: &str, field: Json) -> Json {
    if let Json::Object(entries) = &mut value {
        entries.push((key.to_string(), field));
    }
    value
}

/// Offline stereo render using an explicit mixer snapshot and limiter state
/// (same short end fade as `engine::render_module`).
fn render_module_with_mix(
    module: &Module,
    mix: &MixSnapshot,
    limiter_enabled: bool,
    limiter_ceiling_db: f64,
    rate: u32,
    max_seconds: f64,
) -> Vec<f32> {
    let mut e = Engine::new(module.clone(), rate);
    e.apply_mix_snapshot(mix);
    e.set_limiter_enabled(limiter_enabled);
    let ceiling = 10.0f32.powf((limiter_ceiling_db.clamp(-24.0, 0.0) / 20.0) as f32);
    e.set_limiter_ceiling(ceiling);
    e.stop_at_end = true;
    e.play_song(0, 0);
    let max_frames = (max_seconds.max(0.1) * rate as f64) as usize;
    let mut out: Vec<f32> = Vec::new();
    let mut buf = [0.0f32; 2 * 1024];
    while e.playing && out.len() / 2 < max_frames {
        e.render(&mut buf);
        let remaining = max_frames - out.len() / 2;
        let take = remaining.min(1024) * 2;
        out.extend_from_slice(&buf[..take]);
    }
    let frames = out.len() / 2;
    if frames == 0 {
        return vec![0.0; 2];
    }
    let fade_frames = (rate as usize / 200).min(frames);
    for i in 0..fade_frames {
        let idx = frames - 1 - i;
        let g = i as f32 / fade_frames as f32;
        out[idx * 2] *= g;
        out[idx * 2 + 1] *= g;
    }
    out
}

impl AgentSession {
    pub(crate) fn export_midi(&mut self, args: &Json) -> Result<Json, String> {
        let path_str = args
            .get("path")
            .and_then(Json::as_str)
            .ok_or("missing 'path'")?;
        let path = PathBuf::from(path_str);
        let parse_channels = |args: &Json| -> Result<Option<Vec<usize>>, String> {
            if let Some(arr) = args.get("channels").and_then(Json::as_array) {
                let mut list = Vec::with_capacity(arr.len());
                for (i, item) in arr.iter().enumerate() {
                    let ch = item
                        .as_usize()
                        .ok_or_else(|| format!("channels[{i}] must be a 0-based integer"))?;
                    if ch >= self.module.channels {
                        return Err(format!(
                            "channel {ch} out of range (song has {} channels)",
                            self.module.channels
                        ));
                    }
                    list.push(ch);
                }
                Ok(Some(list))
            } else {
                Ok(None)
            }
        };
        let scope_name = args
            .get("scope")
            .and_then(Json::as_str)
            .unwrap_or("song")
            .trim()
            .to_ascii_lowercase();
        let (scope, channels) = match scope_name.as_str() {
            "song" => (MidiExportScope::Song, parse_channels(args)?),
            "pattern" => {
                let pattern = args.get("pattern").and_then(Json::as_usize).unwrap_or(0);
                if pattern >= self.module.patterns.len() {
                    return Err(format!(
                        "pattern {pattern} not found (song has {} patterns)",
                        self.module.patterns.len()
                    ));
                }
                (MidiExportScope::Pattern { pattern }, parse_channels(args)?)
            }
            "selection" => {
                let pattern = args.get("pattern").and_then(Json::as_usize).unwrap_or(0);
                let Some(pat) = self.module.patterns.get(pattern) else {
                    return Err(format!(
                        "pattern {pattern} not found (song has {} patterns)",
                        self.module.patterns.len()
                    ));
                };
                let row_start = args.get("row_start").and_then(Json::as_usize).unwrap_or(0);
                let row_end = args
                    .get("row_end")
                    .and_then(Json::as_usize)
                    .unwrap_or(pat.rows);
                if row_start >= row_end || row_end > pat.rows {
                    return Err(format!(
                        "selection rows [{row_start},{row_end}) are invalid for pattern {pattern} ({} rows)",
                        pat.rows
                    ));
                }
                let sel_channels = match parse_channels(args)? {
                    Some(list) => list,
                    None => (0..self.module.channels.min(MAX_CHANNELS)).collect(),
                };
                if sel_channels.is_empty() {
                    return Err("selection MIDI export needs at least one channel".into());
                }
                (
                    MidiExportScope::Selection {
                        pattern,
                        row_start,
                        row_end,
                        channels: sel_channels,
                    },
                    None,
                )
            }
            other => {
                return Err(format!(
                    "unknown MIDI scope '{other}' (use 'song', 'pattern', or 'selection')"
                ))
            }
        };
        let bpm = match args.get("bpm") {
            Some(v) => {
                let b = v.as_u64().ok_or("'bpm' must be an integer 32..255")?;
                if !(32..=255).contains(&b) {
                    return Err("'bpm' must be in 32..=255".into());
                }
                Some(b as u16)
            }
            None => None,
        };
        let res = write_midi(
            &self.module,
            &MidiExportOptions {
                channels,
                bpm,
                scope,
            },
        )?;
        crate::write_file_atomic(&path, &res.bytes)
            .map_err(|e| format!("cannot write MIDI file: {e}"))?;
        let mut fields = match export_to_json(&res) {
            Json::Object(pairs) => pairs,
            _ => Vec::new(),
        };
        fields.push((
            "exported".to_string(),
            Json::str(path.to_string_lossy().to_string()),
        ));
        Ok(Json::Object(fields))
    }
}
