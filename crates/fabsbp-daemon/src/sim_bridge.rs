//! Daemon-side bridge hosting the live `M8` `SimulationEngine`, `JobPreviewDto`,
//! `PreflightReport`, and `RecoveryPlan` for `M9.2` (`R-024`) IPC clients.

use crate::engine::{EngineTelemetry, SimulationEngine};
use crate::preflight::PreflightReport;
use crate::preview::{build_job_preview, JobPreviewDto};
use crate::profile_store::{
    build_profile_document, default_profiles_dir, list_profiles, load_profile_document,
    save_profile_to_dir, ProfileDocumentDto, ProfileSummaryDto, SaveProfileOutcome,
};
use crate::DaemonError;
use fabsbp_core::{Point3Mm, ZEstablishmentMethod, ZReferenceSurface};
use fabsbp_journal::{FailureClass, RecoveryPlan};
use fabsbp_profile::{
    parse_profile_toml, DustExtractionConfig, DustExtractionMode, HomingConfig, JobSetupOverride,
    JobSetupRequirements, MachineCapabilities, MachineProfile, MeasuredValue, MotionLimitsMmMin,
    ProfileLifecycle, SpindleConfig, SpindleKind, WorkflowPolicy, WorkingEnvelopeMm, WorkshopSetup,
    XyOriginStrategy, ZPlateConfig, PROFILE_FORMAT_VERSION,
};
use fabsbp_protocol::fake::InjectedFault;
use fabsbp_sbp::compile_sbp;
use std::path::{Path, PathBuf};

/// Active offline simulation session owned by `MachineDaemon` (`LEVEL 0 — OFFLINE ONLY`).
pub struct SimSession {
    pub engine: SimulationEngine,
    pub profiles_dir: PathBuf,
    pub active_profile_path: PathBuf,
    pub active_job_override: Option<JobSetupOverride>,
    pub preview: Option<JobPreviewDto>,
    pub last_preflight: Option<PreflightReport>,
    pub last_recovery_plan: Option<RecoveryPlan>,
    pub journal_path: PathBuf,
    pub dust_active: bool,
}

impl SimSession {
    /// Creates a new simulation session initialized with the workshop ShopBot PRS profile.
    pub fn new() -> Self {
        Self::with_profiles_dir(default_profiles_dir())
    }

    /// Creates a simulation session anchored to an explicit profiles directory (useful in tests).
    pub fn with_profiles_dir(profiles_dir: PathBuf) -> Self {
        let (profile, active_profile_path) = load_default_workshop_profile(&profiles_dir);
        let journal_path =
            std::env::temp_dir().join(format!("fabsbp-daemon-job-{}.ndjson", std::process::id()));
        Self {
            engine: SimulationEngine::new(profile),
            profiles_dir,
            active_profile_path,
            active_job_override: None,
            preview: None,
            last_preflight: None,
            last_recovery_plan: None,
            journal_path,
            dust_active: false,
        }
    }

    /// Lists all profiles discovered in the daemon's profiles directory.
    #[must_use]
    pub fn list_profiles(&self) -> Vec<ProfileSummaryDto> {
        list_profiles(&self.profiles_dir, &self.engine.profile().id)
    }

    /// Returns the active profile document including validation report and deterministic TOML.
    #[must_use]
    pub fn active_profile_document(&self) -> ProfileDocumentDto {
        build_profile_document(self.engine.profile(), &self.active_profile_path)
    }

    /// Loads any profile file from disk for inspection without activating it.
    pub fn load_profile(&self, path_str: &str) -> Result<ProfileDocumentDto, DaemonError> {
        load_profile_document(Path::new(path_str))
    }

    /// Loads, validates, and activates a profile from disk on the live simulation engine.
    pub fn select_profile(&mut self, path_str: &str) -> Result<ProfileDocumentDto, DaemonError> {
        let path = PathBuf::from(path_str);
        let doc = load_profile_document(&path)?;
        if !doc.validation.is_valid {
            return Err(DaemonError::Ipc(format!(
                "impossible d'activer un profil invalide ({} erreur(s))",
                doc.validation.errors.len()
            )));
        }
        self.active_profile_path = path;
        self.active_job_override = None;
        self.engine.set_profile(doc.profile.clone());
        self.refresh_preflight();
        Ok(doc)
    }

    /// Validates and persists a `MachineProfile` to disk, optionally activating it on the engine.
    pub fn save_profile(
        &mut self,
        profile: MachineProfile,
        create_new: bool,
        activate: bool,
    ) -> Result<SaveProfileOutcome, DaemonError> {
        let outcome = save_profile_to_dir(&self.profiles_dir, profile, create_new)?;
        if let SaveProfileOutcome::Saved(ref doc) = outcome {
            if activate || doc.profile.id == self.engine.profile().id {
                self.active_profile_path = PathBuf::from(&doc.path);
                self.engine.set_profile(doc.profile.clone());
                self.refresh_preflight();
            }
        }
        Ok(outcome)
    }

    /// Sets or clears a temporary per-job setup override without mutating the base profile.
    pub fn set_job_override(&mut self, job_override: Option<JobSetupOverride>) {
        self.active_job_override = job_override;
        self.refresh_preflight();
    }

    /// Resolves effective setup requirements for the active profile + temporary job override.
    #[must_use]
    pub fn resolved_requirements(&self) -> JobSetupRequirements {
        self.engine
            .resolved_requirements(self.active_job_override.as_ref())
    }

    /// Compiles and loads an `.sbp` file from disk into `SimulationEngine` + preview cache.
    pub fn load_sbp_file(&mut self, path_str: &str) -> Result<JobPreviewDto, DaemonError> {
        let path = Path::new(path_str);
        let raw = std::fs::read_to_string(path).map_err(|e| {
            DaemonError::Ipc(format!(
                "lecture fichier .sbp impossible ({path_str}) : {e}"
            ))
        })?;
        let display_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("job.sbp");
        let plan = compile_sbp(display_name, &raw).map_err(|f| {
            DaemonError::Ipc(format!(
                "compilation .sbp refusée ({} erreur(s))",
                f.errors.len()
            ))
        })?;

        self.engine
            .load_job(display_name, plan.clone(), Some(&self.journal_path))
            .map_err(|e| DaemonError::Ipc(e.to_string()))?;

        let timeline = self
            .engine
            .timeline()
            .ok_or_else(|| DaemonError::Ipc("chronologie absente après chargement".to_owned()))?;
        let preview = build_job_preview(&plan, timeline, Some(path_str.to_owned()));
        self.preview = Some(preview.clone());
        self.last_recovery_plan = None;
        self.refresh_preflight();
        Ok(preview)
    }

    pub fn refresh_preflight(&mut self) {
        self.engine
            .refresh_setup_state(self.active_job_override.as_ref());
        if let Ok(rep) = self.engine.run_preflight(self.active_job_override.as_ref()) {
            self.last_preflight = Some(rep);
        }
    }

    pub fn home_xy(&mut self) {
        self.engine.simulate_machine_homing_xy();
        self.refresh_preflight();
    }

    pub fn set_work_origin(&mut self, x_mm: f64, y_mm: f64) {
        self.engine.set_work_origin_xy(Point3Mm {
            x: x_mm,
            y: y_mm,
            z: 0.0,
        });
        self.refresh_preflight();
    }

    pub fn set_z_reference(&mut self, surface: ZReferenceSurface, method: ZEstablishmentMethod) {
        self.engine.set_z_reference(surface, method);
        self.refresh_preflight();
    }

    pub fn confirm_tool_fixture(&mut self) {
        self.engine.confirm_tool_and_fixture();
        self.refresh_preflight();
    }

    pub fn start_job(&mut self) -> Result<(), DaemonError> {
        self.last_recovery_plan = None;
        self.engine
            .start_job(self.active_job_override.as_ref())
            .map_err(|e| DaemonError::Ipc(e.to_string()))
    }

    pub fn step_batch(&mut self, max_events: usize) -> Result<(), DaemonError> {
        let count = max_events.clamp(1, 64);
        match self.engine.run_until_stop(count) {
            Ok(_) => Ok(()),
            Err(err) => {
                let failure = self
                    .engine
                    .last_fault_class()
                    .unwrap_or(FailureClass::HostUsbDisconnect);
                self.last_recovery_plan = self
                    .engine
                    .plan_recovery_from_disk(&self.journal_path, failure)
                    .ok();
                self.refresh_preflight();
                Err(DaemonError::Ipc(err.to_string()))
            }
        }
    }

    pub fn request_pause(&mut self) -> Result<(), DaemonError> {
        self.engine
            .request_pause()
            .map_err(|e| DaemonError::Ipc(e.to_string()))
    }

    pub fn manual_jog(&mut self, delta_mm: Point3Mm) -> Result<(), DaemonError> {
        self.engine
            .manual_jog(delta_mm)
            .map(|_| ())
            .map_err(|e| DaemonError::Ipc(e.to_string()))
    }

    pub fn go_to(
        &mut self,
        x_mm: f64,
        y_mm: f64,
        z_mm: f64,
        safe_z_first: bool,
    ) -> Result<(), DaemonError> {
        self.engine
            .go_to_work(
                Point3Mm {
                    x: x_mm,
                    y: y_mm,
                    z: z_mm,
                },
                safe_z_first,
            )
            .map(|_| ())
            .map_err(|e| DaemonError::Ipc(e.to_string()))
    }

    pub fn prepare_reentry(&mut self) -> Result<(), DaemonError> {
        self.engine
            .prepare_reentry()
            .map_err(|e| DaemonError::Ipc(e.to_string()))
    }

    pub fn resume_job(&mut self) -> Result<(), DaemonError> {
        self.engine
            .resume_job()
            .map_err(|e| DaemonError::Ipc(e.to_string()))
    }

    pub fn abort_job(&mut self) -> Result<(), DaemonError> {
        self.dust_active = false;
        self.engine
            .abort_job()
            .map_err(|e| DaemonError::Ipc(e.to_string()))
    }

    pub fn set_feed_override(&mut self, pct: u16) -> Result<(), DaemonError> {
        self.engine
            .set_feed_override(pct)
            .map(|_| ())
            .map_err(|e| DaemonError::Ipc(e.to_string()))
    }

    pub fn inject_fault(&mut self, kind: &str) -> Result<(), DaemonError> {
        let fault = match kind {
            "disconnect" => InjectedFault::DisconnectOnNextTransfer,
            "in4" => InjectedFault::TriggerStopInputIn4,
            "checksum" => InjectedFault::CorruptNextAckChecksum,
            other => {
                return Err(DaemonError::Ipc(format!("panne inconnue : {other}")));
            }
        };
        self.engine.inject_fault(fault);
        Ok(())
    }

    pub fn reset_fault(&mut self) {
        self.engine.clear_fault_state();
        self.last_recovery_plan = None;
        self.refresh_preflight();
    }

    pub fn telemetry(&self) -> EngineTelemetry {
        self.engine.telemetry()
    }
}

impl Default for SimSession {
    fn default() -> Self {
        Self::new()
    }
}

fn load_default_workshop_profile(profiles_dir: &Path) -> (MachineProfile, PathBuf) {
    let default_path = profiles_dir.join("shopbot-prs-atelier.toml");
    let candidates = [
        default_path.clone(),
        PathBuf::from("profiles/shopbot-prs-atelier.toml"),
        PathBuf::from("../profiles/shopbot-prs-atelier.toml"),
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../profiles/shopbot-prs-atelier.toml"),
    ];
    for candidate in candidates {
        if let Ok(raw) = std::fs::read_to_string(&candidate) {
            if let Ok(profile) = parse_profile_toml(&raw) {
                return (profile, candidate);
            }
        }
    }
    (fallback_workshop_profile(), default_path)
}

fn fallback_workshop_profile() -> MachineProfile {
    MachineProfile {
        format_version: PROFILE_FORMAT_VERSION,
        id: "shopbot-prs-atelier".to_owned(),
        name: "ShopBot PRS Atelier (600 × 1200 mm)".to_owned(),
        revision: 3,
        lifecycle: ProfileLifecycle::Configured,
        capabilities: MachineCapabilities {
            controller_family: "ShopBot V2xx (fw 222)".to_owned(),
            envelope_mm: WorkingEnvelopeMm {
                x_max_mm: MeasuredValue::Confirmed { value: 600.0 },
                y_max_mm: MeasuredValue::Confirmed { value: 1200.0 },
                z_travel_mm: MeasuredValue::Confirmed { value: 152.4 },
            },
            motion_limits: MotionLimitsMmMin {
                max_cut_feed_xy: MeasuredValue::Confirmed { value: 3000.0 },
                max_cut_feed_z: MeasuredValue::Confirmed { value: 1200.0 },
                max_jog_xy: MeasuredValue::Confirmed { value: 9144.0 },
                max_jog_z: MeasuredValue::Confirmed { value: 4572.0 },
            },
            spindle: SpindleConfig {
                kind: SpindleKind::Vfd,
                min_rpm: MeasuredValue::Confirmed { value: 6000 },
                max_rpm: MeasuredValue::Confirmed { value: 18000 },
                warmup_seconds: 2,
                speed_controlled_by_software: true,
                start_output_pin: Some(MeasuredValue::Confirmed { value: 1 }),
            },
        },
        workshop: WorkshopSetup {
            homing: HomingConfig {
                x_has_switch: true,
                y_has_switch: true,
                z_has_switch: false,
                x_input_pin: Some(MeasuredValue::Confirmed { value: 2 }),
                y_input_pin: Some(MeasuredValue::Confirmed { value: 3 }),
                z_input_pin: None,
            },
            z_plate: Some(ZPlateConfig {
                enabled: true,
                thickness_mm: MeasuredValue::Confirmed { value: 3.2 },
                input_pin: MeasuredValue::Confirmed { value: 1 },
                approach_feed_mm_min: MeasuredValue::Confirmed { value: 300.0 },
            }),
            dust_extraction: DustExtractionConfig {
                wired: true,
                mode: DustExtractionMode::OutputRelay,
                output_pin: Some(MeasuredValue::Placeholder {
                    value: 5,
                    note: "Sortie libre OUT5–OUT12 à confirmer lors du câblage de l'aspiration"
                        .to_owned(),
                }),
                input_pin: None,
                spinup_delay_seconds: 3,
            },
            park_position_mm: None,
            fixed_stops: Vec::new(),
        },
        workflow: WorkflowPolicy {
            guided_setup_by_default: true,
            require_xy_homing: true,
            default_xy_origin: XyOriginStrategy::StockFrontLeft,
            default_z_surface: ZReferenceSurface::Spoilboard,
            default_z_method: ZEstablishmentMethod::MotorizedZPlate,
            pre_job_actions: Vec::new(),
            post_job_actions: Vec::new(),
        },
    }
}
