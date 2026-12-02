//! File-backed `MachineProfile` repository and validation DTOs for `fabsbp-daemon` (`M9.3` / `R-025`).
//!
//! Keeps all TOML parsing, `fabsbp-profile` validation, revision incrementing, and safe atomic
//! writes strictly inside the isolated daemon boundary (`ADR-0001`).

use crate::DaemonError;
use fabsbp_profile::{
    parse_profile_toml, to_profile_toml, validate_profile, MachineProfile, ProfileLifecycle,
    ProfileValidationReport,
};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Owned, IPC-serializable version of `fabsbp_profile::ProfileDiagnostic`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfileDiagnosticDto {
    pub code: String,
    pub field: String,
    pub message: String,
}

/// Owned, IPC-serializable validation report returned over local NDJSON IPC.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfileValidationDto {
    pub is_valid: bool,
    pub errors: Vec<ProfileDiagnosticDto>,
    pub placeholder_fields: Vec<String>,
}

impl From<&ProfileValidationReport> for ProfileValidationDto {
    fn from(report: &ProfileValidationReport) -> Self {
        Self {
            is_valid: report.is_valid(),
            errors: report
                .errors
                .iter()
                .map(|e| ProfileDiagnosticDto {
                    code: e.code.to_owned(),
                    field: e.field.clone(),
                    message: e.message.clone(),
                })
                .collect(),
            placeholder_fields: report.placeholder_fields.clone(),
        }
    }
}

/// Compact summary of one discovered `MachineProfile` TOML file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfileSummaryDto {
    pub id: String,
    pub name: String,
    pub revision: u32,
    pub path: String,
    pub lifecycle_stage: String,
    pub is_valid: bool,
    pub placeholder_count: usize,
    pub is_active: bool,
}

/// Complete profile document returned for inspection and editing in the UI.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProfileDocumentDto {
    pub path: String,
    pub profile: MachineProfile,
    pub validation: ProfileValidationDto,
    pub toml_preview: String,
}

/// Formats the lifecycle stage as a stable snake_case identifier.
#[must_use]
pub fn lifecycle_stage_label(lifecycle: &ProfileLifecycle) -> &'static str {
    match lifecycle {
        ProfileLifecycle::Draft => "draft",
        ProfileLifecycle::Configured => "configured",
        ProfileLifecycle::SoftwareValidated => "software_validated",
        ProfileLifecycle::PhysicallyValidated { .. } => "physically_validated",
    }
}

/// Sanitizes a profile identifier into a safe filename stem (`[a-z0-9-_]`).
pub fn sanitize_profile_id(raw: &str) -> Result<String, DaemonError> {
    let mut out = String::new();
    for ch in raw.trim().chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
        } else if (ch == '-' || ch == '_' || ch == ' ') && !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    let trimmed = out.trim_matches('-').to_owned();
    if trimmed.is_empty() {
        return Err(DaemonError::Ipc(
            "identifiant de profil invalide : utilisez au moins une lettre ou un chiffre"
                .to_owned(),
        ));
    }
    Ok(trimmed)
}

/// Resolves the workshop `profiles/` directory in a workspace checkout, falling back to a local dir.
#[must_use]
pub fn default_profiles_dir() -> PathBuf {
    let candidates = [
        PathBuf::from("profiles"),
        PathBuf::from("../profiles"),
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../profiles"),
    ];
    for candidate in candidates {
        if candidate.is_dir() {
            return candidate.canonicalize().unwrap_or(candidate);
        }
    }
    std::env::temp_dir().join("fabsbp-profiles")
}

/// Lists all valid or parseable `.toml` profiles in `profiles_dir`, sorted by `id`.
#[must_use]
pub fn list_profiles(profiles_dir: &Path, active_profile_id: &str) -> Vec<ProfileSummaryDto> {
    let Ok(entries) = std::fs::read_dir(profiles_dir) else {
        return Vec::new();
    };
    let mut list = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("toml") {
            continue;
        }
        if let Ok(raw) = std::fs::read_to_string(&path) {
            if let Ok(profile) = parse_profile_toml(&raw) {
                let validation = validate_profile(&profile);
                list.push(ProfileSummaryDto {
                    is_active: profile.id == active_profile_id,
                    lifecycle_stage: lifecycle_stage_label(&profile.lifecycle).to_owned(),
                    is_valid: validation.is_valid(),
                    placeholder_count: validation.placeholder_fields.len(),
                    id: profile.id,
                    name: profile.name,
                    revision: profile.revision,
                    path: path.to_string_lossy().into_owned(),
                });
            }
        }
    }
    list.sort_by(|a, b| a.id.cmp(&b.id));
    list
}

/// Builds a `ProfileDocumentDto` from an in-memory `MachineProfile` and its file path.
#[must_use]
pub fn build_profile_document(profile: &MachineProfile, path: &Path) -> ProfileDocumentDto {
    let report = validate_profile(profile);
    let toml_preview = to_profile_toml(profile).unwrap_or_default();
    ProfileDocumentDto {
        path: path.to_string_lossy().into_owned(),
        profile: profile.clone(),
        validation: ProfileValidationDto::from(&report),
        toml_preview,
    }
}

/// Loads and parses a `MachineProfile` from a TOML path on disk.
pub fn load_profile_document(path: &Path) -> Result<ProfileDocumentDto, DaemonError> {
    let raw = std::fs::read_to_string(path).map_err(|e| {
        DaemonError::Ipc(format!(
            "lecture du profil impossible ({}) : {e}",
            path.display()
        ))
    })?;
    let profile = parse_profile_toml(&raw)
        .map_err(|e| DaemonError::Ipc(format!("profil TOML invalide : {e}")))?;
    Ok(build_profile_document(&profile, path))
}

/// Outcome of attempting to save a profile to disk.
pub enum SaveProfileOutcome {
    Saved(Box<ProfileDocumentDto>),
    Invalid {
        validation: ProfileValidationDto,
        message: String,
    },
}

/// Validates and persists a `MachineProfile` to `<profiles_dir>/<sanitized-id>.toml`.
///
/// Refuses to write any profile with validation errors (`PROF-001`..`PROF-009`), never silently
/// promotes lifecycle stages, and increments `revision` deterministically on update.
pub fn save_profile_to_dir(
    profiles_dir: &Path,
    mut profile: MachineProfile,
    create_new: bool,
) -> Result<SaveProfileOutcome, DaemonError> {
    let safe_id = sanitize_profile_id(&profile.id)?;
    profile.id.clone_from(&safe_id);

    let report = validate_profile(&profile);
    let validation = ProfileValidationDto::from(&report);
    if !validation.is_valid {
        let summary = validation
            .errors
            .iter()
            .map(|e| format!("[{}] {}", e.code, e.message))
            .collect::<Vec<_>>()
            .join(" ; ");
        return Ok(SaveProfileOutcome::Invalid {
            validation,
            message: format!("Profil refusé : {summary}"),
        });
    }

    std::fs::create_dir_all(profiles_dir).map_err(|e| {
        DaemonError::Ipc(format!(
            "création du dossier profils impossible ({}) : {e}",
            profiles_dir.display()
        ))
    })?;

    let target_path = profiles_dir.join(format!("{safe_id}.toml"));
    if create_new {
        if target_path.exists() {
            return Err(DaemonError::Ipc(format!(
                "un profil nommé '{safe_id}.toml' existe déjà ; choisissez un autre identifiant"
            )));
        }
        profile.revision = 1;
    } else if target_path.exists() {
        let previous_rev = std::fs::read_to_string(&target_path)
            .ok()
            .and_then(|raw| parse_profile_toml(&raw).ok())
            .map_or(profile.revision, |prev| prev.revision);
        profile.revision = previous_rev.max(profile.revision).saturating_add(1);
    } else if profile.revision == 0 {
        profile.revision = 1;
    }

    let serialized = to_profile_toml(&profile)
        .map_err(|e| DaemonError::Ipc(format!("sérialisation TOML impossible : {e}")))?;

    // Atomic temp-file write + rename inside the profiles directory.
    let tmp_path = profiles_dir.join(format!(".{safe_id}.toml.tmp.{}", std::process::id()));
    std::fs::write(&tmp_path, serialized.as_bytes()).map_err(|e| {
        DaemonError::Ipc(format!(
            "écriture temporaire du profil impossible ({}) : {e}",
            tmp_path.display()
        ))
    })?;
    std::fs::rename(&tmp_path, &target_path).map_err(|e| {
        let _ = std::fs::remove_file(&tmp_path);
        DaemonError::Ipc(format!(
            "enregistrement du profil impossible ({}) : {e}",
            target_path.display()
        ))
    })?;

    Ok(SaveProfileOutcome::Saved(Box::new(build_profile_document(
        &profile,
        &target_path,
    ))))
}
