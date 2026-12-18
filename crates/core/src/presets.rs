//! Presets: named snapshots of the clicking settings.

use crate::settings::{Preset, PresetSnapshot, Settings, MAX_PRESETS, PRESET_NAME_MAX};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum PresetError {
    #[error("preset not found")]
    NotFound,
    #[error("at most {MAX_PRESETS} presets")]
    TooMany,
    #[error("not a preset file: {0}")]
    InvalidFile(String),
}

/// A unique name: `base`, then `base 2`, `base 3`...
pub fn unique_name(settings: &Settings, base: &str, except_id: Option<&str>) -> String {
    let base: String = base.trim().chars().take(PRESET_NAME_MAX).collect();
    let base = if base.is_empty() { "Preset".to_string() } else { base };
    let taken = |name: &str| {
        settings.presets.iter().any(|p| Some(p.id.as_str()) != except_id && p.name.eq_ignore_ascii_case(name))
    };
    if !taken(&base) {
        return base;
    }
    (2..)
        .map(|n| {
            let suffix = format!(" {n}");
            let room = PRESET_NAME_MAX.saturating_sub(suffix.len());
            format!("{}{suffix}", base.chars().take(room).collect::<String>())
        })
        .find(|candidate| !taken(candidate))
        .unwrap_or(base)
}

fn new_id(settings: &Settings, now: u64) -> String {
    let mut n = now;
    loop {
        let id = format!("p{n:x}");
        if !settings.presets.iter().any(|p| p.id == id) {
            return id;
        }
        n += 1;
    }
}

/// Saves the current clicking settings as a new preset and makes it active.
pub fn create(settings: &mut Settings, name: &str, now: u64) -> Result<String, PresetError> {
    if settings.presets.len() >= MAX_PRESETS {
        return Err(PresetError::TooMany);
    }
    let id = new_id(settings, now);
    let preset = Preset {
        id: id.clone(),
        name: unique_name(settings, name, None),
        created_at: now,
        updated_at: now,
        snapshot: settings.snapshot(),
    };
    settings.presets.push(preset);
    settings.active_preset = Some(id.clone());
    Ok(id)
}

/// Overwrites a preset with the current clicking settings.
pub fn overwrite(settings: &mut Settings, id: &str, now: u64) -> Result<(), PresetError> {
    let snapshot = settings.snapshot();
    let preset = settings.presets.iter_mut().find(|p| p.id == id).ok_or(PresetError::NotFound)?;
    preset.snapshot = snapshot;
    preset.updated_at = now;
    settings.active_preset = Some(id.to_string());
    Ok(())
}

pub fn apply(settings: &mut Settings, id: &str) -> Result<(), PresetError> {
    let snapshot = settings.presets.iter().find(|p| p.id == id).ok_or(PresetError::NotFound)?.snapshot.clone();
    settings.apply_snapshot(&snapshot);
    settings.active_preset = Some(id.to_string());
    Ok(())
}

pub fn rename(settings: &mut Settings, id: &str, name: &str) -> Result<(), PresetError> {
    let name = unique_name(settings, name, Some(id));
    let preset = settings.presets.iter_mut().find(|p| p.id == id).ok_or(PresetError::NotFound)?;
    preset.name = name;
    Ok(())
}

pub fn duplicate(settings: &mut Settings, id: &str, now: u64) -> Result<String, PresetError> {
    if settings.presets.len() >= MAX_PRESETS {
        return Err(PresetError::TooMany);
    }
    let source = settings.presets.iter().find(|p| p.id == id).ok_or(PresetError::NotFound)?.clone();
    let new = new_id(settings, now);
    let name = unique_name(settings, &format!("{} copy", source.name), None);
    settings.presets.push(Preset {
        id: new.clone(),
        name,
        created_at: now,
        updated_at: now,
        snapshot: source.snapshot,
    });
    Ok(new)
}

pub fn delete(settings: &mut Settings, id: &str) -> Result<(), PresetError> {
    let before = settings.presets.len();
    settings.presets.retain(|p| p.id != id);
    if settings.presets.len() == before {
        return Err(PresetError::NotFound);
    }
    if settings.active_preset.as_deref() == Some(id) {
        settings.active_preset = None;
    }
    Ok(())
}

pub fn reorder(settings: &mut Settings, ids: &[String]) {
    let mut ordered: Vec<Preset> =
        ids.iter().filter_map(|id| settings.presets.iter().find(|p| &p.id == id).cloned()).collect();
    for preset in &settings.presets {
        if !ordered.iter().any(|p| p.id == preset.id) {
            ordered.push(preset.clone());
        }
    }
    settings.presets = ordered;
}

/// The portable file format for sharing presets.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PresetFile {
    format: String,
    presets: Vec<ExportedPreset>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ExportedPreset {
    name: String,
    snapshot: PresetSnapshot,
}

const FORMAT: &str = "clicker-presets/1";

pub fn export(settings: &Settings, ids: &[String]) -> String {
    let presets = settings
        .presets
        .iter()
        .filter(|p| ids.is_empty() || ids.contains(&p.id))
        .map(|p| ExportedPreset { name: p.name.clone(), snapshot: p.snapshot.clone() })
        .collect();
    serde_json::to_string_pretty(&PresetFile { format: FORMAT.into(), presets }).unwrap_or_default()
}

/// Adds the presets of an exported file. Returns how many were imported.
pub fn import(settings: &mut Settings, text: &str, now: u64) -> Result<usize, PresetError> {
    let file: PresetFile = serde_json::from_str(text).map_err(|e| PresetError::InvalidFile(e.to_string()))?;
    if file.format != FORMAT {
        return Err(PresetError::InvalidFile(format!("unsupported format `{}`", file.format)));
    }
    if settings.presets.len() + file.presets.len() > MAX_PRESETS {
        return Err(PresetError::TooMany);
    }
    let count = file.presets.len();
    for (i, mut exported) in file.presets.into_iter().enumerate() {
        exported.snapshot.sanitize();
        let id = new_id(settings, now + i as u64);
        let name = unique_name(settings, &exported.name, None);
        settings.presets.push(Preset { id, name, created_at: now, updated_at: now, snapshot: exported.snapshot });
    }
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_apply_and_rename_keep_names_unique() {
        let mut s = Settings::default();
        s.cadence.rate = 80.0;
        let a = create(&mut s, "Farm", 1).unwrap();
        let b = create(&mut s, "farm", 2).unwrap();
        assert_eq!(s.presets[1].name, "farm 2");
        assert_eq!(s.active_preset.as_deref(), Some(b.as_str()));
        s.cadence.rate = 5.0;
        apply(&mut s, &a).unwrap();
        assert_eq!(s.cadence.rate, 80.0);
        rename(&mut s, &b, "Farm").unwrap();
        assert_eq!(s.presets[1].name, "Farm 2");
        rename(&mut s, &a, "Farm").unwrap();
        assert_eq!(s.presets[0].name, "Farm", "renaming to its own name is fine");
    }

    #[test]
    fn overwrite_duplicate_delete_and_reorder() {
        let mut s = Settings::default();
        let a = create(&mut s, "A", 1).unwrap();
        s.cadence.rate = 12.0;
        overwrite(&mut s, &a, 5).unwrap();
        assert_eq!(s.presets[0].snapshot.cadence.rate, 12.0);
        let copy = duplicate(&mut s, &a, 6).unwrap();
        assert_eq!(s.presets[1].name, "A copy");
        reorder(&mut s, std::slice::from_ref(&copy));
        assert_eq!(s.presets[0].id, copy);
        delete(&mut s, &a).unwrap();
        assert_eq!(s.active_preset, None);
        assert_eq!(delete(&mut s, &a), Err(PresetError::NotFound));
    }

    #[test]
    fn export_import_round_trip_and_rejects_garbage() {
        let mut s = Settings::default();
        s.cadence.rate = 42.0;
        create(&mut s, "Shared", 1).unwrap();
        let text = export(&s, &[]);
        let mut other = Settings::default();
        assert_eq!(import(&mut other, &text, 9), Ok(1));
        assert_eq!(other.presets[0].name, "Shared");
        assert_eq!(other.presets[0].snapshot.cadence.rate, 42.0);
        assert!(matches!(import(&mut other, "{}", 9), Err(PresetError::InvalidFile(_))));
        let wrong = text.replace("clicker-presets/1", "other/9");
        assert!(matches!(import(&mut other, &wrong, 9), Err(PresetError::InvalidFile(_))));
    }

    #[test]
    fn the_preset_count_is_capped() {
        let mut s = Settings::default();
        for i in 0..MAX_PRESETS {
            create(&mut s, "P", i as u64).unwrap();
        }
        assert_eq!(create(&mut s, "P", 99), Err(PresetError::TooMany));
    }
}
