//! Durable storage for named / per-file XY work-origin presets (`R-029`).
//!
//! Safety invariants:
//! - Presets store ONLY absolute **machine** XY coordinates (`machine_x_mm`, `machine_y_mm`),
//!   captured strictly while `X` and `Y` are homed (`Trusted`) and `X0`/`Y0` are trusted.
//! - Restoration is ALWAYS explicit (never silent on `.sbp` load), requires `XY` homed,
//!   and NEVER modifies or trusts `Z0` while `z_has_switch = false`.

use crate::DaemonError;
use fabsbp_core::ZReferenceSurface;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// One saved absolute-machine XY work origin (per `.sbp` file or reusable fixture/jig).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WorkOriginPreset {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub source_file: Option<String>,
    pub machine_x_mm: f64,
    pub machine_y_mm: f64,
    #[serde(default)]
    pub preferred_z_surface: Option<ZReferenceSurface>,
    pub saved_at_epoch_ms: u64,
    #[serde(default)]
    pub note: Option<String>,
}

/// Default persistent JSON path (`~/.fabsbp/work-origins.json`).
#[must_use]
pub fn default_work_origins_path() -> PathBuf {
    std::env::var_os("HOME")
        .map_or_else(std::env::temp_dir, PathBuf::from)
        .join(".fabsbp")
        .join("work-origins.json")
}

/// Persistent collection of saved work-origin presets backed by a single JSON file.
#[derive(Debug, Clone)]
pub struct WorkOriginStore {
    path: PathBuf,
    presets: Vec<WorkOriginPreset>,
}

impl WorkOriginStore {
    /// Opens or initializes a preset store at `path` (missing file starts empty).
    #[must_use]
    pub fn open(path: PathBuf) -> Self {
        let presets = load_presets_from_disk(&path).unwrap_or_default();
        Self { path, presets }
    }

    #[must_use]
    pub fn presets(&self) -> &[WorkOriginPreset] {
        &self.presets
    }

    #[must_use]
    pub fn get(&self, id: &str) -> Option<&WorkOriginPreset> {
        self.presets.iter().find(|p| p.id == id)
    }

    /// Saves or updates a preset by normalized ID, persisting atomically to disk.
    #[allow(clippy::similar_names)]
    pub fn upsert(
        &mut self,
        name: &str,
        source_file: Option<String>,
        machine_x_mm: f64,
        machine_y_mm: f64,
        preferred_z_surface: Option<ZReferenceSurface>,
        note: Option<String>,
    ) -> Result<WorkOriginPreset, DaemonError> {
        let clean_name = name.trim();
        if clean_name.is_empty() {
            return Err(DaemonError::Ipc(
                "le nom du repère d'origine XY ne peut pas être vide".to_owned(),
            ));
        }
        if !machine_x_mm.is_finite() || !machine_y_mm.is_finite() {
            return Err(DaemonError::Ipc(
                "coordonnées d'origine XY non finies".to_owned(),
            ));
        }
        let id = slugify_id(clean_name);
        let saved_at_epoch_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX));
        let preset = WorkOriginPreset {
            id: id.clone(),
            name: clean_name.to_owned(),
            source_file: source_file
                .map(|s| s.trim().to_owned())
                .filter(|s| !s.is_empty()),
            machine_x_mm,
            machine_y_mm,
            preferred_z_surface,
            saved_at_epoch_ms,
            note: note.map(|s| s.trim().to_owned()).filter(|s| !s.is_empty()),
        };
        if let Some(existing) = self.presets.iter_mut().find(|p| p.id == id) {
            *existing = preset.clone();
        } else {
            self.presets.push(preset.clone());
        }
        self.presets
            .sort_by(|a, b| b.saved_at_epoch_ms.cmp(&a.saved_at_epoch_ms));
        self.persist()?;
        Ok(preset)
    }

    /// Deletes a preset by ID and persists to disk.
    pub fn delete(&mut self, id: &str) -> Result<bool, DaemonError> {
        let before = self.presets.len();
        self.presets.retain(|p| p.id != id);
        let removed = self.presets.len() != before;
        if removed {
            self.persist()?;
        }
        Ok(removed)
    }

    fn persist(&self) -> Result<(), DaemonError> {
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| {
                DaemonError::Ipc(format!(
                    "création dossier repères XY {} échouée : {e}",
                    parent.display()
                ))
            })?;
        }
        let json = serde_json::to_string_pretty(&self.presets)
            .map_err(|e| DaemonError::Ipc(format!("sérialisation repères XY échouée : {e}")))?;
        let tmp_path = self.path.with_extension("json.tmp");
        std::fs::write(&tmp_path, json).map_err(|e| {
            DaemonError::Ipc(format!(
                "écriture repères XY {} échouée : {e}",
                tmp_path.display()
            ))
        })?;
        std::fs::rename(&tmp_path, &self.path).map_err(|e| {
            DaemonError::Ipc(format!(
                "remplacement atomique {} échoué : {e}",
                self.path.display()
            ))
        })
    }
}

fn load_presets_from_disk(path: &Path) -> Option<Vec<WorkOriginPreset>> {
    let raw = std::fs::read_to_string(path).ok()?;
    serde_json::from_str::<Vec<WorkOriginPreset>>(&raw).ok()
}

fn slugify_id(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    let mut prev_dash = false;
    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            prev_dash = false;
        } else if !prev_dash && !out.is_empty() {
            out.push('-');
            prev_dash = true;
        }
    }
    let trimmed = out.trim_end_matches('-');
    if trimmed.is_empty() {
        "repere-xy".to_owned()
    } else {
        trimmed.to_owned()
    }
}
