//! Durable storage for named / per-file XY work-origin presets (`R-029`, `AUD-009`).
//!
//! Safety invariants:
//! - Presets store ONLY absolute **machine** XY coordinates (`machine_x_mm`, `machine_y_mm`),
//!   captured strictly while `X` and `Y` are homed (`Trusted`) and `X0`/`Y0` are trusted.
//! - Each preset records its exact provenance (`live_machine`, `simulated`, or `legacy_unverified`
//!   for older JSON entries) and active machine profile identity (`profile_id`, `profile_revision`).
//! - In-memory state is published STRICTLY AFTER atomic disk persistence succeeds; an unreadable
//!   or corrupt JSON file is surfaced explicitly (`load_error`) and never silently overwritten.
//! - Restoration is ALWAYS explicit (never silent on `.sbp` load), requires `XY` homed,
//!   and NEVER modifies or trusts `Z0` while `z_has_switch = false`.

use crate::DaemonError;
use fabsbp_core::ZReferenceSurface;
use serde::{Deserialize, Serialize};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Origin provenance of a saved XY work-origin preset (`AUD-009`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkOriginProvenance {
    /// Captured from a real homed ShopBot V2xx controller (`ST50`).
    LiveMachine,
    /// Captured in offline simulation mode (`LEVEL 0`).
    Simulated,
    /// Legacy preset loaded from an older file without provenance metadata ("provenance à confirmer").
    #[default]
    LegacyUnverified,
}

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
    /// Honest capture provenance (`live_machine`, `simulated`, or `legacy_unverified`, `AUD-009`).
    #[serde(default)]
    pub provenance: WorkOriginProvenance,
    /// Active machine profile ID at capture time, when recorded (`AUD-009`).
    #[serde(default)]
    pub profile_id: Option<String>,
    /// Active machine profile revision at capture time, when recorded (`AUD-009`).
    #[serde(default)]
    pub profile_revision: Option<u32>,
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
    load_error: Option<String>,
}

impl WorkOriginStore {
    /// Opens or initializes a preset store at `path`.
    ///
    /// - Missing file (`NotFound`) starts cleanly empty with `load_error = None`.
    /// - Unreadable or corrupt JSON preserves `load_error = Some(...)` so the UI surfaces it
    ///   and refuses to silently overwrite the damaged file (`AUD-009`).
    #[must_use]
    pub fn open(path: PathBuf) -> Self {
        match load_presets_from_disk(&path) {
            Ok(presets) => Self {
                path,
                presets,
                load_error: None,
            },
            Err(err) => Self {
                path,
                presets: Vec::new(),
                load_error: Some(err),
            },
        }
    }

    #[must_use]
    pub fn presets(&self) -> &[WorkOriginPreset] {
        &self.presets
    }

    #[must_use]
    pub fn load_error(&self) -> Option<&str> {
        self.load_error.as_deref()
    }

    #[must_use]
    pub fn get(&self, id: &str) -> Option<&WorkOriginPreset> {
        self.presets.iter().find(|p| p.id == id)
    }

    /// Saves or updates a preset by normalized ID, persisting atomically to disk BEFORE
    /// mutating in-memory state (`AUD-009`).
    #[allow(clippy::similar_names, clippy::too_many_arguments)]
    pub fn upsert(
        &mut self,
        name: &str,
        source_file: Option<String>,
        machine_x_mm: f64,
        machine_y_mm: f64,
        preferred_z_surface: Option<ZReferenceSurface>,
        note: Option<String>,
        provenance: WorkOriginProvenance,
        profile_id: Option<String>,
        profile_revision: Option<u32>,
    ) -> Result<WorkOriginPreset, DaemonError> {
        if let Some(ref err) = self.load_error {
            return Err(DaemonError::Ipc(format!(
                "enregistrement refusé pour protéger le fichier existant illisible : {err}"
            )));
        }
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
        let slug = slugify_id(clean_name);
        // Scope canonical ID with `::` (never emitted by `slugify_id`) so legacy IDs like
        // `"sim-gabarit"` (a real preset named "Sim Gabarit") can NEVER collide with `"sim::gabarit"` (`Point 5`).
        let prov_prefix = match provenance {
            WorkOriginProvenance::LiveMachine => "live",
            WorkOriginProvenance::Simulated => "sim",
            WorkOriginProvenance::LegacyUnverified => "legacy",
        };
        let id = format!("{prov_prefix}::{slug}");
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
            provenance,
            profile_id,
            profile_revision,
        };
        let mut candidate = self.presets.clone();
        // Recognize and cleanly migrate legacy entries in place without ever overwriting across
        // live vs simulated provenances or creating duplicates (`Point 5`):
        // - LiveMachine matches LiveMachine or LegacyUnverified of the same normalized name.
        // - Simulated matches ONLY Simulated of the same normalized name (never touching Live/Legacy).
        // - LegacyUnverified matches ONLY LegacyUnverified.
        let matching_idx = candidate.iter().position(|p| {
            let compatible = match provenance {
                WorkOriginProvenance::LiveMachine => matches!(
                    p.provenance,
                    WorkOriginProvenance::LiveMachine | WorkOriginProvenance::LegacyUnverified
                ),
                WorkOriginProvenance::Simulated => p.provenance == WorkOriginProvenance::Simulated,
                WorkOriginProvenance::LegacyUnverified => {
                    p.provenance == WorkOriginProvenance::LegacyUnverified
                }
            };
            compatible && (p.id == id || slugify_id(&p.name) == slug)
        });
        if let Some(idx) = matching_idx {
            candidate[idx] = preset.clone();
        } else {
            candidate.push(preset.clone());
        }
        candidate.sort_by(|a, b| b.saved_at_epoch_ms.cmp(&a.saved_at_epoch_ms));
        // Persist BEFORE publishing to in-memory `self.presets` (`AUD-009`).
        persist_presets(&self.path, &candidate)?;
        self.presets = candidate;
        Ok(preset)
    }

    /// Deletes a preset by ID, persisting atomically to disk BEFORE mutating memory (`AUD-009`).
    pub fn delete(&mut self, id: &str) -> Result<bool, DaemonError> {
        if let Some(ref err) = self.load_error {
            return Err(DaemonError::Ipc(format!(
                "suppression refusée pour protéger le fichier existant illisible : {err}"
            )));
        }
        let mut candidate = self.presets.clone();
        let before = candidate.len();
        candidate.retain(|p| p.id != id);
        let removed = candidate.len() != before;
        if removed {
            persist_presets(&self.path, &candidate)?;
            self.presets = candidate;
        }
        Ok(removed)
    }
}

fn persist_presets(path: &Path, presets: &[WorkOriginPreset]) -> Result<(), DaemonError> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| {
            DaemonError::Ipc(format!(
                "création dossier repères XY {} échouée : {e}",
                parent.display()
            ))
        })?;
    }
    let json = serde_json::to_string_pretty(presets)
        .map_err(|e| DaemonError::Ipc(format!("sérialisation repères XY échouée : {e}")))?;
    let tmp_path = path.with_extension("json.tmp");
    std::fs::write(&tmp_path, json).map_err(|e| {
        DaemonError::Ipc(format!(
            "écriture repères XY {} échouée : {e}",
            tmp_path.display()
        ))
    })?;
    std::fs::rename(&tmp_path, path).map_err(|e| {
        let _ = std::fs::remove_file(&tmp_path);
        DaemonError::Ipc(format!(
            "remplacement atomique {} échoué : {e}",
            path.display()
        ))
    })
}

fn load_presets_from_disk(path: &Path) -> Result<Vec<WorkOriginPreset>, String> {
    let raw = match std::fs::read_to_string(path) {
        Ok(s) => s,
        Err(err) if err.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(err) => {
            return Err(format!(
                "fichier repères XY illisible ({}) : {err}",
                path.display()
            ));
        }
    };
    serde_json::from_str::<Vec<WorkOriginPreset>>(&raw)
        .map_err(|err| format!("fichier repères XY corrompu ({}) : {err}", path.display()))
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
