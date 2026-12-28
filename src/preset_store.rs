//! User-created Sound Lab presets stored in the per-user config directory.
//!
//! The file lives next to `theme`/`settings` (`presets` on Linux/macOS and
//! `%APPDATA%\loomtrak\presets` on Windows). Each line is either a comment or
//! `<name> TAB <hex recipe>`, where the recipe is the existing versioned
//! `encode_sound_params` blob. Unknown/malformed lines are skipped so a file
//! from a newer build never breaks older ones.

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use crate::synth::{
    decode_sound_params, encode_sound_params, preset_count, preset_info, preset_params,
    presets_for_model, SoundModel, SoundParams,
};

/// Virtual preset indices at or above this value refer to custom presets in
/// the loaded `user_presets` list; built-in indices stay unchanged.
pub const CUSTOM_PRESET_BASE: usize = 1_000_000;
pub const MAX_PRESET_NAME: usize = 22;

#[derive(Clone, Debug, PartialEq)]
pub struct UserPreset {
    pub name: String,
    pub params: SoundParams,
}

impl UserPreset {
    pub fn model(&self) -> SoundModel {
        self.params.model
    }
}

/// Per-user preset file path, next to the theme/settings files.
pub fn preset_path() -> Option<PathBuf> {
    super::ui::theme::config_path().map(|p| p.with_file_name("presets"))
}

/// Normalize a user-entered preset name; rejects empty/control-only names.
pub fn sanitize_preset_name(name: &str) -> Result<String, String> {
    let cleaned: String = name
        .chars()
        .filter(|c| !c.is_control() && *c != '\t' && *c != '\n' && *c != '\r')
        .collect();
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        return Err("Preset name cannot be empty".into());
    }
    if trimmed.chars().count() > MAX_PRESET_NAME {
        return Err(format!(
            "Preset name is too long (max {MAX_PRESET_NAME} characters)"
        ));
    }
    Ok(trimmed.to_string())
}

fn hex_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        let _ = write!(out, "{b:02X}");
    }
    out
}

fn hex_decode(hex: &str) -> Option<Vec<u8>> {
    let hex = hex.trim();
    if hex.len() % 2 != 0 || !hex.is_ascii() {
        return None;
    }
    let bytes = hex.as_bytes();
    let mut out = Vec::with_capacity(bytes.len() / 2);
    for pair in bytes.chunks_exact(2) {
        let hi = (pair[0] as char).to_digit(16)?;
        let lo = (pair[1] as char).to_digit(16)?;
        out.push(((hi << 4) | lo) as u8);
    }
    Some(out)
}

/// Parse the preset file text. Invalid entries are ignored.
pub fn parse_presets(text: &str) -> Vec<UserPreset> {
    let mut presets = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((name, hex)) = line.split_once('\t') else {
            continue;
        };
        let Ok(name) = sanitize_preset_name(name) else {
            continue;
        };
        let Some(bytes) = hex_decode(hex) else {
            continue;
        };
        let mut pos = 0usize;
        let Ok(params) = decode_sound_params(&bytes, &mut pos) else {
            continue;
        };
        if pos != bytes.len() {
            continue;
        }
        presets.push(UserPreset { name, params });
    }
    presets
}

/// Serialize custom presets into the text format.
pub fn serialize_presets(presets: &[UserPreset]) -> String {
    let mut out = String::from("# LoomTrak custom Sound Lab presets v1\n");
    for p in presets {
        let Some(name) = sanitize_preset_name(&p.name).ok() else {
            continue;
        };
        let mut blob = Vec::new();
        encode_sound_params(&p.params, &mut blob);
        let _ = writeln!(out, "{name}\t{}", hex_encode(&blob));
    }
    out
}

pub fn load_presets_from(path: &Path) -> Vec<UserPreset> {
    fs::read_to_string(path)
        .map(|text| parse_presets(&text))
        .unwrap_or_default()
}

pub fn save_presets_to(path: &Path, presets: &[UserPreset]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Could not create {}: {e}", parent.display()))?;
    }
    let text = serialize_presets(presets);
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, text).map_err(|e| format!("Could not write {}: {e}", tmp.display()))?;
    fs::rename(&tmp, path).map_err(|e| format!("Could not save {}: {e}", path.display()))
}

pub fn load_presets() -> Vec<UserPreset> {
    preset_path()
        .map(|p| load_presets_from(&p))
        .unwrap_or_default()
}

pub fn save_presets(presets: &[UserPreset]) -> Result<(), String> {
    let path = preset_path().ok_or("No user config directory is available for presets")?;
    save_presets_to(&path, presets)
}

/// Insert a preset or replace an existing custom preset with the same name
/// (case-insensitive). Returns its index in `presets`.
pub fn upsert_preset(
    presets: &mut Vec<UserPreset>,
    name: &str,
    params: &SoundParams,
) -> Result<usize, String> {
    let name = sanitize_preset_name(name)?;
    if let Some(pos) = presets
        .iter()
        .position(|p| p.name.eq_ignore_ascii_case(&name))
    {
        presets[pos].params = params.clone();
        Ok(pos)
    } else {
        presets.push(UserPreset {
            name,
            params: params.clone(),
        });
        Ok(presets.len() - 1)
    }
}

pub fn is_custom_index(idx: usize) -> bool {
    idx >= CUSTOM_PRESET_BASE
}

pub fn custom_index(idx: usize) -> Option<usize> {
    idx.checked_sub(CUSTOM_PRESET_BASE)
}

pub fn custom_virtual_index(idx: usize) -> usize {
    CUSTOM_PRESET_BASE + idx
}

/// Browser entries for a model: built-in preset indices first, then virtual
/// indices of matching custom presets.
pub fn preset_entries_for_model(model: SoundModel, user_presets: &[UserPreset]) -> Vec<usize> {
    let mut entries = presets_for_model(model);
    for (i, p) in user_presets.iter().enumerate() {
        if p.model() == model {
            entries.push(custom_virtual_index(i));
        }
    }
    entries
}

/// Resolve any built-in or virtual custom preset index.
pub fn resolve_preset(idx: usize, user_presets: &[UserPreset]) -> Option<(String, SoundParams)> {
    if let Some(ci) = custom_index(idx) {
        let p = user_presets.get(ci)?;
        Some((p.name.clone(), p.params.clone()))
    } else if idx < preset_count() {
        Some((preset_info(idx).name.to_string(), preset_params(idx)))
    } else {
        None
    }
}

/// Display/cycling state for the GRID LOOM3 preset selector.
#[derive(Clone, Debug, PartialEq)]
pub struct AcidPresetLookup {
    /// Built-in LOOM3 indices followed by matching custom preset indices.
    pub entries: Vec<usize>,
    /// Active preset name, or the sample/layer name when edited manually.
    pub name: String,
    /// Position in `entries` of the exact-patch match or name fallback.
    pub position: Option<usize>,
    /// True when the matched entry is a user-created preset.
    pub custom: bool,
}

/// Find the LOOM3 preset matching `patch` (exact recipe), falling back to a
/// matching sample/layer name so arrows continue from the last applied preset
/// after manual knob edits. Never reads the filesystem.
pub fn acid_preset_lookup(
    patch: &crate::model::AcidPatch,
    fallback_name: &str,
    user_presets: &[UserPreset],
) -> AcidPresetLookup {
    let entries = preset_entries_for_model(SoundModel::Acid, user_presets);
    for (pos, &idx) in entries.iter().enumerate() {
        if let Some((name, params)) = resolve_preset(idx, user_presets) {
            if params.model == SoundModel::Acid && params.acid == *patch {
                return AcidPresetLookup {
                    entries,
                    name,
                    position: Some(pos),
                    custom: is_custom_index(idx),
                };
            }
        }
    }
    let fallback = fallback_name.trim();
    if !fallback.is_empty() {
        for (pos, &idx) in entries.iter().enumerate() {
            if let Some((name, _)) = resolve_preset(idx, user_presets) {
                if name.eq_ignore_ascii_case(fallback) {
                    return AcidPresetLookup {
                        entries,
                        name: fallback.to_string(),
                        position: Some(pos),
                        custom: is_custom_index(idx),
                    };
                }
            }
        }
    }
    AcidPresetLookup {
        entries,
        name: if fallback.is_empty() {
            "Custom".into()
        } else {
            fallback.to_string()
        },
        position: None,
        custom: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_path(tag: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "loomtrak_presets_test_{}_{}.txt",
            std::process::id(),
            tag
        ))
    }

    #[test]
    fn custom_presets_roundtrip_all_models_and_skip_bad_lines() {
        let path = temp_path("roundtrip");
        let _ = fs::remove_file(&path);
        let mut acid = SoundParams::defaults(SoundModel::Acid);
        acid.acid.cutoff = 44;
        acid.acid.sub_level = 60;
        acid.acid.key_track = 35;
        acid.acid.amp_release = 70;
        let mut sid = SoundParams::defaults(SoundModel::Sid);
        sid.sid.pulse_width = 30;
        sid.sid.ring_mod = true;
        let mut synth = SoundParams::defaults(SoundModel::Synth);
        synth.brightness = 13;
        let presets = vec![
            UserPreset {
                name: "My Acid".into(),
                params: acid.clone(),
            },
            UserPreset {
                name: "My SID".into(),
                params: sid.clone(),
            },
            UserPreset {
                name: "My Synth".into(),
                params: synth.clone(),
            },
        ];
        save_presets_to(&path, &presets).unwrap();
        assert_eq!(load_presets_from(&path), presets);
        let text = serialize_presets(&presets);
        let noisy = format!("{text}\nbroken-line\nbad\tZZ\n\n# comment\n");
        assert_eq!(parse_presets(&noisy), presets);
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn acid_preset_lookup_matches_patch_then_name_and_reports_custom() {
        let acid_entries = presets_for_model(SoundModel::Acid);
        let first_idx = acid_entries[0];
        let first_patch = preset_params(first_idx).acid;
        let lookup = acid_preset_lookup(&first_patch, "", &[]);
        assert_eq!(lookup.position, Some(0));
        assert_eq!(lookup.entries.len(), acid_entries.len());
        assert_eq!(lookup.name, preset_info(first_idx).name);
        assert!(!lookup.custom);

        // Manual edits fall back to the layer name and keep the arrows in bank.
        let mut edited = first_patch;
        edited.cutoff = edited.cutoff.saturating_add(1) % 101;
        if edited == first_patch {
            edited.cutoff = (edited.cutoff + 1) % 101;
        }
        let fallback = acid_preset_lookup(&edited, &lookup.name, &[]);
        assert_eq!(fallback.position, Some(0));
        assert_eq!(fallback.name, lookup.name);

        // Custom LOOM3 presets are appended and marked custom.
        let custom = UserPreset {
            name: "My L3".into(),
            params: SoundParams {
                acid: edited,
                ..SoundParams::defaults(SoundModel::Acid)
            },
        };
        let with_custom = acid_preset_lookup(&edited, "", &[custom]);
        assert_eq!(
            with_custom.position,
            Some(presets_for_model(SoundModel::Acid).len())
        );
        assert_eq!(with_custom.name, "My L3");
        assert!(with_custom.custom);
        assert!(acid_preset_lookup(&edited, "Unknown Sound", &[])
            .position
            .is_none());
    }

    #[test]
    fn upsert_replaces_matching_name_and_entries_split_by_model() {
        let mut list = Vec::new();
        let mut acid = SoundParams::defaults(SoundModel::Acid);
        acid.acid.cutoff = 10;
        let i0 = upsert_preset(&mut list, "Riff", &acid).unwrap();
        assert_eq!(i0, 0);
        let mut acid2 = acid.clone();
        acid2.acid.cutoff = 90;
        let i1 = upsert_preset(&mut list, " riff ", &acid2).unwrap();
        assert_eq!(i1, 0);
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].params.acid.cutoff, 90);
        let synth = SoundParams::defaults(SoundModel::Synth);
        upsert_preset(&mut list, "Pad", &synth).unwrap();
        assert_eq!(list.len(), 2);

        let acid_entries = preset_entries_for_model(SoundModel::Acid, &list);
        assert_eq!(
            acid_entries.len(),
            presets_for_model(SoundModel::Acid).len() + 1
        );
        assert_eq!(*acid_entries.last().unwrap(), custom_virtual_index(0));
        assert!(is_custom_index(*acid_entries.last().unwrap()));
        assert_eq!(
            resolve_preset(custom_virtual_index(0), &list).unwrap().0,
            "Riff"
        );
        let synth_entries = preset_entries_for_model(SoundModel::Synth, &list);
        assert_eq!(*synth_entries.last().unwrap(), custom_virtual_index(1));
        assert_eq!(
            resolve_preset(custom_virtual_index(1), &list).unwrap().0,
            "Pad"
        );
        assert!(sanitize_preset_name("   ").is_err());
        assert_eq!(sanitize_preset_name("a\tb").unwrap(), "ab");
    }
}
