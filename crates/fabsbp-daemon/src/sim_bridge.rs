//! Daemon-side bridge hosting the live `M8` `SimulationEngine`, `JobPreviewDto`,
//! `PreflightReport`, and `RecoveryPlan` for `M9.2` (`R-024`) IPC clients.

use crate::engine::{EngineTelemetry, SimulationEngine};
use crate::preflight::PreflightReport;
use crate::preview::{build_job_preview, JobPreviewDto};
use crate::profile_store::{
    build_profile_document, default_profiles_dir, list_profiles, load_profile_document,
    save_profile_to_dir, ProfileDocumentDto, ProfileSummaryDto, SaveProfileOutcome,
};
use crate::workflow::{
    action_kind_str, effective_park_position, effective_tool_change_position, WorkflowSequenceKind,
    WorkflowSnapshotDto, WorkflowStepStatus, WorkflowTracker,
};
use crate::DaemonError;
use fabsbp_core::{
    Axis, ExecutionLifecycle, Point3Mm, TrustLevel, ZEstablishmentMethod, ZReferenceSurface,
};
use fabsbp_journal::{
    allocate_unique_journal_path, default_journal_dir, FailureClass, RecoveryPlan,
};
use fabsbp_profile::validate_profile;
use fabsbp_profile::{
    default_tool_change_actions, parse_profile_toml, DustExtractionConfig, DustExtractionMode,
    HomingConfig, JobSetupOverride, JobSetupRequirements, MachineCapabilities, MachineProfile,
    MeasuredValue, MotionLimitsMmMin, PostProbeRetract, ProfileLifecycle, SpindleConfig,
    SpindleKind, WorkflowAction, WorkflowPolicy, WorkingEnvelopeMm, WorkshopSetup,
    XyOriginStrategy, ZPlateConfig, PROFILE_FORMAT_VERSION,
};
use fabsbp_protocol::fake::InjectedFault;
use fabsbp_protocol::live_manual::{JogLeaseState, CONTINUOUS_JOG_LEASE_TTL};
use fabsbp_protocol::motion_planner::{ContourConfig, ContourMode};
use fabsbp_sbp::compile_sbp;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy)]
struct SimContinuousJog {
    lease_id: u64,
    axis: Axis,
    dir: i8,
    speed_mm_s: f64,
    last_step_at: Instant,
    expires_at: Instant,
}

#[derive(Debug, Clone, Copy)]
struct SimPendingProbe {
    probe_id: u64,
    surface: ZReferenceSurface,
    completes_at: Instant,
}

/// Active offline simulation session owned by `MachineDaemon` (`LEVEL 0 — OFFLINE ONLY`).
pub struct SimSession {
    pub engine: SimulationEngine,
    pub profiles_dir: PathBuf,
    pub active_profile_path: PathBuf,
    pub profile_is_fallback: bool,
    pub active_job_override: Option<JobSetupOverride>,
    pub workflow: WorkflowTracker,
    pub preview: Option<JobPreviewDto>,
    pub preview_source_path: Option<String>,
    pub preview_revision: u64,
    pub contour_config: ContourConfig,
    pub last_preflight: Option<PreflightReport>,
    pub last_recovery_plan: Option<RecoveryPlan>,
    pub journals_dir: PathBuf,
    pub journal_path: PathBuf,
    pub dust_active: bool,
    sim_jog_lease: JogLeaseState,
    sim_active_jog: Option<SimContinuousJog>,
    sim_pending_probe: Option<SimPendingProbe>,
    next_sim_probe_id: u64,
}

impl SimSession {
    /// Creates a new simulation session initialized with the workshop ShopBot PRS profile.
    pub fn new() -> Self {
        Self::with_profiles_dir(default_profiles_dir())
    }

    /// Creates a simulation session anchored to an explicit profiles directory (useful in tests).
    pub fn with_profiles_dir(profiles_dir: PathBuf) -> Self {
        let (profile, active_profile_path, profile_is_fallback) =
            load_default_workshop_profile(&profiles_dir);
        let journals_dir = default_journal_dir();
        let journal_path = allocate_unique_journal_path(&journals_dir, "sim-job");
        Self {
            engine: SimulationEngine::new(profile),
            profiles_dir,
            active_profile_path,
            profile_is_fallback,
            active_job_override: None,
            workflow: WorkflowTracker::default(),
            preview: None,
            preview_source_path: None,
            preview_revision: 0,
            contour_config: ContourConfig::default(),
            last_preflight: None,
            last_recovery_plan: None,
            journals_dir,
            journal_path,
            dust_active: false,
            sim_jog_lease: JogLeaseState::default(),
            sim_active_jog: None,
            sim_pending_probe: None,
            next_sim_probe_id: 0,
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
        self.profile_is_fallback = false;
        self.active_job_override = None;
        self.workflow.reset_all_steps();
        self.engine.set_profile(doc.profile.clone());
        self.rebuild_preview();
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
                self.profile_is_fallback = false;
                self.workflow.reset_all_steps();
                self.engine.set_profile(doc.profile.clone());
                self.rebuild_preview();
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
        use std::io::Read;

        /// Maximum `.sbp` source file size accepted by the daemon (`16 MiB`, `AUD-013`).
        const MAX_SBP_FILE_BYTES: u64 = 16 * 1024 * 1024;

        let path = Path::new(path_str);
        // Bound the read strictly on the ALREADY-OPEN file handle (no TOCTOU metadata/read gap).
        let file = std::fs::File::open(path).map_err(|e| {
            DaemonError::Ipc(format!(
                "lecture fichier .sbp impossible ({path_str}) : {e}"
            ))
        })?;
        let mut raw = String::new();
        file.take(MAX_SBP_FILE_BYTES + 1)
            .read_to_string(&mut raw)
            .map_err(|e| {
                DaemonError::Ipc(format!(
                    "lecture fichier .sbp impossible ({path_str}) : {e}"
                ))
            })?;
        if (raw.len() as u64) > MAX_SBP_FILE_BYTES {
            return Err(DaemonError::Ipc(format!(
                "fichier .sbp trop volumineux (> {MAX_SBP_FILE_BYTES} octets)"
            )));
        }
        let display_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("job.sbp");
        let plan = compile_sbp(display_name, &raw).map_err(|f| {
            let first_detail = f.errors.first().map_or_else(String::new, |err| {
                format!(" — ligne {} [{}] : {}", err.line, err.code, err.message)
            });
            DaemonError::Ipc(format!(
                "compilation .sbp refusée ({} erreur(s){first_detail})",
                f.errors.len()
            ))
        })?;

        let next_journal_path = allocate_unique_journal_path(&self.journals_dir, "sim-job");
        self.engine
            .load_job(display_name, plan.clone(), Some(&next_journal_path))
            .map_err(|e| DaemonError::Ipc(e.to_string()))?;
        self.journal_path = next_journal_path;

        let profile = self.engine.profile().clone();
        let override_pct = self.engine.telemetry().feed_override_pct;
        let timeline = self
            .engine
            .timeline()
            .ok_or_else(|| DaemonError::Ipc("chronologie absente après chargement".to_owned()))?;
        let preview = build_job_preview(
            &plan,
            timeline,
            Some(path_str.to_owned()),
            &profile,
            override_pct,
            &self.contour_config,
        );
        self.preview_source_path = Some(path_str.to_owned());
        self.preview_revision = self.preview_revision.saturating_add(1);
        self.preview = Some(preview.clone());
        self.last_recovery_plan = None;
        self.refresh_preflight();
        Ok(preview)
    }

    /// Rebuilds the preview & feed map whenever profile, feed override, or contour settings change (`R-033`, `R-034`).
    pub fn rebuild_preview(&mut self) {
        let (Some(plan), Some(timeline)) = (self.engine.plan(), self.engine.timeline()) else {
            return;
        };
        let profile = self.engine.profile().clone();
        let override_pct = self.engine.telemetry().feed_override_pct;
        let preview = build_job_preview(
            plan,
            timeline,
            self.preview_source_path.clone(),
            &profile,
            override_pct,
            &self.contour_config,
        );
        self.preview_revision = self.preview_revision.saturating_add(1);
        self.preview = Some(preview);
    }

    /// Updates contour mode / tolerances and immediately recalculates preview & validation warnings (`R-034`).
    pub fn set_contour_config(
        &mut self,
        mode: &str,
        max_deviation_mm: Option<f64>,
        arc_chord_tolerance_mm: Option<f64>,
    ) -> Result<(), DaemonError> {
        let parsed_mode = match mode {
            "legacy" => ContourMode::Legacy,
            "exact_stop" => ContourMode::ExactStop,
            "blended" => ContourMode::Blended {
                max_deviation_mm: max_deviation_mm.unwrap_or(0.05),
            },
            other => {
                return Err(DaemonError::Ipc(format!(
                    "mode de contour inconnu : {other} (attendu legacy, exact_stop ou blended)"
                )));
            }
        };
        let mut config = self.contour_config;
        config.mode = parsed_mode;
        if let Some(arc_tol) = arc_chord_tolerance_mm {
            config.arc_chord_tolerance_mm = arc_tol;
        }
        let next_journal = allocate_unique_journal_path(&self.journals_dir, "sim-job");
        if self
            .engine
            .set_contour_config(config, &next_journal)
            .map_err(|e| DaemonError::Ipc(e.to_string()))?
        {
            self.journal_path = next_journal;
        }
        self.contour_config = config;
        self.rebuild_preview();
        self.refresh_preflight();
        Ok(())
    }

    /// Evaluates the live state of pre-job, tool-change, and post-job structured sequences (`M9A`).
    #[must_use]
    pub fn workflow_snapshot(&self) -> WorkflowSnapshotDto {
        let tel = self.engine.telemetry();
        let req = self.resolved_requirements();
        let declared_z = self.preview.as_ref().and_then(|p| p.declared_z_surface);
        let spindle_running = tel.lifecycle == ExecutionLifecycle::Running
            || tel.spindle_rpm_confirmed.unwrap_or(0) > 0;
        self.workflow.snapshot(
            self.engine.profile(),
            &req,
            &tel.machine_state,
            declared_z,
            self.dust_active,
            spindle_running,
        )
    }

    /// Triggers a simulated tool change: invalidates Z0 and tool confirmation while preserving XY.
    pub fn trigger_tool_change(&mut self) -> Result<(), DaemonError> {
        self.engine
            .trigger_tool_change()
            .map_err(|e| DaemonError::Ipc(e.to_string()))?;
        self.workflow
            .reset_sequence(WorkflowSequenceKind::ToolChange);
        let ts = self.engine.clock_ms();
        self.workflow.record_event(
            "invalidation",
            "tool_change_triggered",
            "Changement d’outil déclenché : Z0 invalidé, confiance XY conservée",
            ts,
        );
        self.refresh_preflight();
        Ok(())
    }

    /// Safe one-click tool-change move: stops spindle, invalidates Z0 (preserving XY),
    /// lifts Z safely, and moves the simulated head to `tool_change_position_mm`.
    pub fn go_to_tool_change_position(&mut self) -> Result<(), DaemonError> {
        self.trigger_tool_change()?;
        let profile = self.engine.profile().clone();
        let target = effective_tool_change_position(&profile);
        self.engine
            .move_to_machine_pose(target)
            .map_err(|e| DaemonError::Ipc(e.to_string()))?;
        let detail = format!(
            "Position changement d’outil atteinte en X={:.0}, Y={:.0}, Z={:.0} mm (Z0 à re-palper)",
            target.x, target.y, target.z
        );
        let ts = self.engine.log_workflow_step(
            "tool_change",
            0,
            "move_to_tool_change_position",
            &detail,
        );
        self.workflow
            .record_event("tool_change", "move_to_tool_change_position", detail, ts);
        self.refresh_preflight();
        Ok(())
    }

    /// Executes one step of a structured workshop sequence on the offline `FakeV2xxController`.
    pub fn run_workflow_step(
        &mut self,
        sequence: WorkflowSequenceKind,
        step_index: usize,
    ) -> Result<(), DaemonError> {
        let profile = self.engine.profile().clone();
        let actions = match sequence {
            WorkflowSequenceKind::PreJob => &profile.workflow.pre_job_actions,
            WorkflowSequenceKind::ToolChange => &profile.workflow.tool_change_actions,
            WorkflowSequenceKind::PostJob => &profile.workflow.post_job_actions,
        };
        let action = actions.get(step_index).cloned().ok_or_else(|| {
            DaemonError::Ipc(format!(
                "étape #{step_index} absente dans la séquence {}",
                sequence.as_str()
            ))
        })?;

        let detail = self.execute_single_workflow_action(&profile, &action)?;
        let kind = action_kind_str(&action);
        let ts = self
            .engine
            .log_workflow_step(sequence.as_str(), step_index, kind, &detail);
        self.workflow
            .record_step(sequence, step_index, kind, detail, ts);
        self.refresh_preflight();
        Ok(())
    }

    /// Executes the entire post-job sequence in deterministic order (spindle stop -> Z retract -> park -> dust off).
    pub fn run_post_job_sequence(&mut self) -> Result<(), DaemonError> {
        let count = self.engine.profile().workflow.post_job_actions.len();
        self.workflow.reset_sequence(WorkflowSequenceKind::PostJob);
        for idx in 0..count {
            self.run_workflow_step(WorkflowSequenceKind::PostJob, idx)?;
        }
        Ok(())
    }

    #[allow(clippy::too_many_lines)]
    fn execute_single_workflow_action(
        &mut self,
        profile: &MachineProfile,
        action: &WorkflowAction,
    ) -> Result<String, DaemonError> {
        let req = self.resolved_requirements();
        let target_z_surface = self
            .preview
            .as_ref()
            .and_then(|p| p.declared_z_surface)
            .unwrap_or(req.required_z_surface);

        match action {
            WorkflowAction::VerifyHomingXy => {
                self.engine.simulate_machine_homing_xy();
                Ok("Référencement XY (IN2/IN3) simulé".to_owned())
            }
            WorkflowAction::VerifyXyOrigin => {
                let pose = self.engine.current_machine_pose_mm();
                self.engine.set_work_origin_xy(Point3Mm {
                    x: pose.x,
                    y: pose.y,
                    z: 0.0,
                });
                Ok(format!(
                    "Origine XY validée en machine ({:.1}, {:.1}) mm sans déplacer la fraise",
                    pose.x, pose.y
                ))
            }
            WorkflowAction::EstablishZReference { method } => {
                if *method == ZEstablishmentMethod::MotorizedZPlate
                    && !profile.workshop.z_plate.as_ref().is_some_and(|p| p.enabled)
                {
                    return Err(DaemonError::Ipc(
                        "palpage Z refusé : platine Z absente ou désactivée".to_owned(),
                    ));
                }
                self.engine.set_z_reference(target_z_surface, *method);
                let retract_z = match profile.workflow.post_probe_retract {
                    PostProbeRetract::SafeZ => self
                        .preview
                        .as_ref()
                        .and_then(|p| p.declared_safe_z_mm)
                        .unwrap_or(25.0),
                    PostProbeRetract::TopLimitSwitch => {
                        if !profile.workshop.homing.z_has_switch {
                            return Err(DaemonError::Ipc(
                                "remontée fin de course Z haut impossible sans capteur Z"
                                    .to_owned(),
                            ));
                        }
                        profile.capabilities.envelope_mm.z_travel_mm.value()
                    }
                };
                let cur = self.engine.current_machine_pose_mm();
                let _ = self.engine.move_to_machine_pose(Point3Mm {
                    x: cur.x,
                    y: cur.y,
                    z: retract_z.min(profile.capabilities.envelope_mm.z_travel_mm.value()),
                });
                Ok(format!(
                    "Z0 établi ({target_z_surface:?}, {method:?}) puis remontée Z={retract_z:.1} mm"
                ))
            }
            WorkflowAction::ConfirmToolAndFixtures => {
                self.engine.confirm_tool_and_fixture();
                Ok("Fraise, pince, bridage et retrait platine Z confirmés".to_owned())
            }
            WorkflowAction::OperatorConfirmation { prompt } => {
                Ok(format!("Confirmé par l’opérateur : {prompt}"))
            }
            WorkflowAction::StartDustExtraction => {
                self.dust_active = true;
                let pin = profile
                    .workshop
                    .dust_extraction
                    .output_pin
                    .as_ref()
                    .map_or(5, MeasuredValue::value);
                Ok(format!("Aspiration activée (OUT{pin}, simulation)"))
            }
            WorkflowAction::StopDustExtraction => {
                self.dust_active = false;
                Ok("Aspiration arrêtée (simulation)".to_owned())
            }
            WorkflowAction::StartSpindleVfd => {
                Ok("Broche VFD prête au démarrage (simulation)".to_owned())
            }
            WorkflowAction::StopSpindleVfd => {
                self.engine.stop_spindle_simulated();
                Ok("Broche VFD arrêtée et confirmée (0 tr/min)".to_owned())
            }
            WorkflowAction::SafeRetractZ => {
                let safe_z = self
                    .preview
                    .as_ref()
                    .and_then(|p| p.declared_safe_z_mm)
                    .unwrap_or(30.0)
                    .max(30.0)
                    .min(profile.capabilities.envelope_mm.z_travel_mm.value());
                let cur = self.engine.current_machine_pose_mm();
                self.engine
                    .move_to_machine_pose(Point3Mm { z: safe_z, ..cur })
                    .map_err(|e| DaemonError::Ipc(e.to_string()))?;
                Ok(format!("Dégagement Z de sécurité à Z={safe_z:.1} mm"))
            }
            WorkflowAction::RetractZToTopSwitch => {
                if !profile.workshop.homing.z_has_switch {
                    return Err(DaemonError::Ipc(
                        "remontée fin de course Z haut refusée : aucun capteur Z configuré"
                            .to_owned(),
                    ));
                }
                let top_z = profile.capabilities.envelope_mm.z_travel_mm.value();
                let cur = self.engine.current_machine_pose_mm();
                self.engine
                    .move_to_machine_pose(Point3Mm { z: top_z, ..cur })
                    .map_err(|e| DaemonError::Ipc(e.to_string()))?;
                Ok(format!(
                    "Remontée au fin de course Z haut (Z={top_z:.1} mm)"
                ))
            }
            WorkflowAction::MoveToPark => {
                let park = effective_park_position(profile);
                self.engine
                    .move_to_machine_pose(park)
                    .map_err(|e| DaemonError::Ipc(e.to_string()))?;
                Ok(format!(
                    "Stationnement parcage en X={:.1}, Y={:.1}, Z={:.1} mm",
                    park.x, park.y, park.z
                ))
            }
            WorkflowAction::MoveToToolChangePosition => {
                let tc = effective_tool_change_position(profile);
                self.engine
                    .move_to_machine_pose(tc)
                    .map_err(|e| DaemonError::Ipc(e.to_string()))?;
                Ok(format!(
                    "Position changement d’outil atteinte en X={:.1}, Y={:.1}, Z={:.1} mm",
                    tc.x, tc.y, tc.z
                ))
            }
        }
    }

    pub fn refresh_preflight(&mut self) {
        self.engine
            .refresh_setup_state(self.active_job_override.as_ref());
        if let Ok(mut rep) = self.engine.run_preflight(self.active_job_override.as_ref()) {
            let wf = self.workflow_snapshot();
            if !wf.pre_job_ready {
                for step in &wf.pre_job_steps {
                    if !matches!(step.status, WorkflowStepStatus::Satisfied) {
                        let msg = format!("Préparation avant tâche incomplète : {}", step.title);
                        if !rep.blockers.contains(&msg) {
                            rep.blockers.push(msg);
                        }
                    }
                }
                rep.passed = rep.blockers.is_empty();
            }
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

    pub fn set_work_origin_axis(&mut self, axis: fabsbp_core::Axis, position_mm: f64) {
        self.engine.set_work_origin_axis(axis, position_mm);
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
        let wf = self.workflow_snapshot();
        if !wf.pre_job_ready {
            let missing: Vec<String> = wf
                .pre_job_steps
                .iter()
                .filter(|s| !matches!(s.status, WorkflowStepStatus::Satisfied))
                .map(|s| s.title.clone())
                .collect();
            return Err(DaemonError::Ipc(format!(
                "séquence avant tâche incomplète : {}",
                missing.join(" ; ")
            )));
        }
        if self.engine.needs_fresh_run() {
            let plan = self
                .engine
                .plan()
                .ok_or_else(|| DaemonError::Ipc("plan absent".into()))?
                .clone();
            let path = allocate_unique_journal_path(&self.journals_dir, "sim-job");
            self.engine
                .load_job(plan.source_file.clone(), plan, Some(&path))
                .map_err(|e| DaemonError::Ipc(e.to_string()))?;
            self.journal_path = path;
        }
        self.engine
            .start_job(self.active_job_override.as_ref())
            .map_err(|e| DaemonError::Ipc(e.to_string()))?;

        // Allumage automatique de l'aspiration au démarrage si exigée/câblée dans le profil.
        if self.resolved_requirements().require_dust_extraction_ready && !self.dust_active {
            self.dust_active = true;
            let pin = self
                .engine
                .profile()
                .workshop
                .dust_extraction
                .output_pin
                .as_ref()
                .map_or(5, MeasuredValue::value);
            let detail = format!("Aspiration allumée automatiquement au démarrage (OUT{pin})");
            let ts = self
                .engine
                .log_workflow_step("pre_job", 0, "start_dust_extraction", &detail);
            self.workflow
                .record_event("pre_job", "start_dust_extraction", detail, ts);
        }
        Ok(())
    }

    pub fn step_batch(&mut self, max_events: usize) -> Result<(), DaemonError> {
        let count = max_events.clamp(1, 64);
        match self.engine.run_until_stop(count) {
            Ok(_) => {
                if self.engine.telemetry().lifecycle == ExecutionLifecycle::Completed
                    && self.dust_active
                {
                    self.dust_active = false;
                }
                Ok(())
            }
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
        self.advance_async_motion();
        if self.sim_active_jog.is_some() || self.sim_pending_probe.is_some() {
            return Err(DaemonError::Ipc(
                "mouvement simulé déjà en cours — attendez la fin ou appuyez sur Stop".to_owned(),
            ));
        }
        self.engine
            .manual_jog(delta_mm)
            .map(|_| ())
            .map_err(|e| DaemonError::Ipc(e.to_string()))
    }

    /// Advances any active lease-bound simulated hold jog or in-flight simulated Z-probe (`R-031`).
    pub fn advance_async_motion(&mut self) {
        let now = Instant::now();
        if let Some(mut jog) = self.sim_active_jog {
            let effective_end = now.min(jog.expires_at);
            let dt = effective_end
                .saturating_duration_since(jog.last_step_at)
                .as_secs_f64();
            if dt > 0.0 {
                let dist = jog.speed_mm_s * dt * f64::from(jog.dir);
                let cur = self.engine.current_machine_pose_mm();
                let env = &self.engine.profile().capabilities.envelope_mm;
                let clamped_delta = match jog.axis {
                    Axis::X => {
                        let target = (cur.x + dist).clamp(0.0, env.x_max_mm.value());
                        Point3Mm {
                            x: target - cur.x,
                            y: 0.0,
                            z: 0.0,
                        }
                    }
                    Axis::Y => {
                        let target = (cur.y + dist).clamp(0.0, env.y_max_mm.value());
                        Point3Mm {
                            x: 0.0,
                            y: target - cur.y,
                            z: 0.0,
                        }
                    }
                    Axis::Z => {
                        let z_min = if self.engine.telemetry().machine_state.z_reference_surface
                            == Some(ZReferenceSurface::Spoilboard)
                            && self.engine.telemetry().machine_state.z_reference_trust
                                == TrustLevel::Trusted
                        {
                            self.engine.telemetry().work_origin_machine_mm.z
                        } else {
                            0.0
                        };
                        let target = (cur.z + dist).clamp(z_min, env.z_travel_mm.value());
                        Point3Mm {
                            x: 0.0,
                            y: 0.0,
                            z: target - cur.z,
                        }
                    }
                };
                if (clamped_delta.x.abs() > 1e-6
                    || clamped_delta.y.abs() > 1e-6
                    || clamped_delta.z.abs() > 1e-6)
                    && self.engine.manual_jog(clamped_delta).is_err()
                {
                    self.sim_jog_lease.revoke(Some(jog.lease_id));
                    self.sim_active_jog = None;
                    return;
                }
                jog.last_step_at = effective_end;
            }
            if !self.sim_jog_lease.is_valid(jog.lease_id, now) || now >= jog.expires_at {
                self.sim_jog_lease.revoke(Some(jog.lease_id));
                self.sim_active_jog = None;
            } else {
                self.sim_active_jog = Some(jog);
            }
        }

        if let Some(probe) = self.sim_pending_probe {
            if now >= probe.completes_at {
                self.sim_pending_probe = None;
                self.engine
                    .set_z_reference(probe.surface, ZEstablishmentMethod::MotorizedZPlate);
                let safe_z = self
                    .preview
                    .as_ref()
                    .and_then(|p| p.declared_safe_z_mm)
                    .unwrap_or(25.0)
                    .min(
                        self.engine
                            .profile()
                            .capabilities
                            .envelope_mm
                            .z_travel_mm
                            .value(),
                    );
                let cur = self.engine.current_machine_pose_mm();
                let _ = self.engine.move_to_machine_pose(Point3Mm {
                    x: cur.x,
                    y: cur.y,
                    z: safe_z,
                });
                self.refresh_preflight();
            }
        }
    }

    /// Returns `true` when simulated continuous jog or simulated Z-probe is currently moving (`R-031`).
    #[must_use]
    pub fn has_active_async_motion(&self) -> bool {
        self.sim_active_jog.is_some() || self.sim_pending_probe.is_some()
    }

    /// Returns the currently active simulated Z-probe ID if still in flight (`R-031`).
    #[must_use]
    pub fn active_probe_id(&self) -> Option<u64> {
        self.sim_pending_probe.map(|p| p.probe_id)
    }

    /// Starts a simulated hold-to-move continuous jog bound to `CONTINUOUS_JOG_LEASE_TTL` (`450 ms`, `R-031`).
    pub fn start_continuous_jog(
        &mut self,
        axis: Axis,
        dir: i8,
        speed_mm_s: Option<f64>,
    ) -> Result<u64, DaemonError> {
        self.advance_async_motion();
        if dir != 1 && dir != -1 {
            return Err(DaemonError::Ipc(
                "direction de jog invalide (attendu +1 ou -1)".to_owned(),
            ));
        }
        if self.sim_active_jog.is_some() || self.sim_pending_probe.is_some() {
            return Err(DaemonError::Ipc(
                "mouvement simulé déjà en cours — relâchez ou arrêtez avant un nouvel axe"
                    .to_owned(),
            ));
        }
        let lc = self.engine.telemetry().lifecycle;
        if matches!(
            lc,
            ExecutionLifecycle::Running
                | ExecutionLifecycle::PauseRequested
                | ExecutionLifecycle::PauseConfirmed
                | ExecutionLifecycle::ManualIntervention
                | ExecutionLifecycle::ResumePreparation
                | ExecutionLifecycle::Faulted
        ) {
            return Err(DaemonError::Ipc(format!(
                "jog continu refusé dans l'état {lc:?}"
            )));
        }
        let limits = &self.engine.profile().capabilities.motion_limits;
        let ceiling_mm_s = match axis {
            Axis::X | Axis::Y => (limits.max_jog_xy.value() / 60.0).clamp(3.5, 60.0),
            Axis::Z => (limits.max_jog_z.value() / 60.0).clamp(3.5, 30.0),
        };
        let default_mm_s = match axis {
            Axis::X | Axis::Y => 25.0_f64.min(ceiling_mm_s),
            Axis::Z => 12.0_f64.min(ceiling_mm_s),
        };
        let eff_speed = speed_mm_s.unwrap_or(default_mm_s).clamp(3.5, ceiling_mm_s);
        let now = Instant::now();
        let lease_id = self.sim_jog_lease.start(now, CONTINUOUS_JOG_LEASE_TTL);
        self.sim_active_jog = Some(SimContinuousJog {
            lease_id,
            axis,
            dir,
            speed_mm_s: eff_speed,
            last_step_at: now,
            expires_at: now + CONTINUOUS_JOG_LEASE_TTL,
        });
        Ok(lease_id)
    }

    /// Renews a simulated continuous-jog lease (`450 ms`); never revives an expired or revoked lease (`R-031`).
    pub fn renew_continuous_jog(&mut self, lease_id: u64) -> bool {
        self.advance_async_motion();
        let now = Instant::now();
        if !self
            .sim_jog_lease
            .renew(lease_id, now, CONTINUOUS_JOG_LEASE_TTL)
        {
            return false;
        }
        if let Some(ref mut jog) = self.sim_active_jog {
            if jog.lease_id == lease_id {
                jog.expires_at = now + CONTINUOUS_JOG_LEASE_TTL;
                return true;
            }
        }
        false
    }

    /// Starts an interruptible simulated Z-plate probe cycle (`R-031`): invalidates Z0 immediately
    /// and publishes `Z0 = Trusted` ONLY after `duration` completes without Stop or session loss.
    pub fn start_interruptible_z_probe(
        &mut self,
        surface: ZReferenceSurface,
        duration: Duration,
    ) -> Result<u64, DaemonError> {
        self.advance_async_motion();
        if self.sim_active_jog.is_some() || self.sim_pending_probe.is_some() {
            return Err(DaemonError::Ipc(
                "mouvement ou palpage déjà en cours".to_owned(),
            ));
        }
        let lc = self.engine.telemetry().lifecycle;
        if matches!(
            lc,
            ExecutionLifecycle::Running
                | ExecutionLifecycle::PauseRequested
                | ExecutionLifecycle::PauseConfirmed
                | ExecutionLifecycle::ManualIntervention
                | ExecutionLifecycle::ResumePreparation
                | ExecutionLifecycle::Faulted
        ) {
            return Err(DaemonError::Ipc(format!(
                "palpage Z refusé dans l'état {lc:?}"
            )));
        }
        if !self
            .engine
            .profile()
            .workshop
            .z_plate
            .as_ref()
            .is_some_and(|p| p.enabled)
        {
            return Err(DaemonError::Ipc(
                "palpage Z refusé : platine Z absente ou désactivée dans le profil".to_owned(),
            ));
        }
        self.engine.invalidate_z_reference(
            "palpage Z mobile en cours (attente confirmation fin de cycle)",
        );
        self.refresh_preflight();
        self.next_sim_probe_id = self.next_sim_probe_id.saturating_add(1).max(1);
        let probe_id = self.next_sim_probe_id;
        self.sim_pending_probe = Some(SimPendingProbe {
            probe_id,
            surface,
            completes_at: Instant::now() + duration,
        });
        Ok(probe_id)
    }

    /// Immediately stops any active simulated continuous jog or in-flight simulated Z-probe (`R-031`).
    pub fn stop_motion(&mut self) {
        let cancelled_probe = self.sim_pending_probe.take();
        self.advance_async_motion();
        if let Some(jog) = self.sim_active_jog.take() {
            self.sim_jog_lease.revoke(Some(jog.lease_id));
        }
        if cancelled_probe.is_some() {
            self.engine
                .invalidate_z_reference("palpage Z interrompu avant confirmation");
            self.refresh_preflight();
        }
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
            .map_err(|e| DaemonError::Ipc(e.to_string()))?;
        self.rebuild_preview();
        Ok(())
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

fn load_default_workshop_profile(profiles_dir: &Path) -> (MachineProfile, PathBuf, bool) {
    let default_path = profiles_dir.join("shopbot-prs-atelier.toml");
    let candidates = [
        default_path.clone(),
        PathBuf::from("profiles/shopbot-prs-atelier.toml"),
        PathBuf::from("../profiles/shopbot-prs-atelier.toml"),
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../profiles/shopbot-prs-atelier.toml"),
    ];
    for candidate in candidates {
        if let Ok(profile) = std::fs::read_to_string(&candidate)
            .ok()
            .and_then(|raw| parse_profile_toml(&raw).ok())
            .ok_or(())
        {
            if validate_profile(&profile).is_valid() {
                return (profile, candidate, false);
            }
        }
    }
    (fallback_demo_profile(), default_path, true)
}

/// Strictly simulation-only fallback profile when no valid TOML profile could be loaded (`AUD-012`).
///
/// Uses a distinct ID (`demo-fallback-simulation`) and `Draft`/`Placeholder` metadata so it can
/// NEVER masquerade as the workshop profile or authorize live hardware motion.
#[allow(clippy::too_many_lines)]
fn fallback_demo_profile() -> MachineProfile {
    MachineProfile {
        format_version: PROFILE_FORMAT_VERSION,
        id: "demo-fallback-simulation".to_owned(),
        name: "Profil de repli (simulation uniquement)".to_owned(),
        revision: 1,
        lifecycle: ProfileLifecycle::Draft,
        capabilities: MachineCapabilities {
            controller_family: "ShopBot V2xx (simulation)".to_owned(),
            envelope_mm: WorkingEnvelopeMm {
                x_max_mm: MeasuredValue::Confirmed { value: 600.0 },
                y_max_mm: MeasuredValue::Confirmed { value: 1200.0 },
                z_travel_mm: MeasuredValue::Confirmed { value: 152.4 },
            },
            motion_limits: MotionLimitsMmMin {
                max_cut_feed_xy: MeasuredValue::Placeholder {
                    value: 3000.0,
                    note: "Profil de repli simulation uniquement".to_owned(),
                },
                max_cut_feed_z: MeasuredValue::Placeholder {
                    value: 1200.0,
                    note: "Profil de repli simulation uniquement".to_owned(),
                },
                max_jog_xy: MeasuredValue::Confirmed { value: 9144.0 },
                max_jog_z: MeasuredValue::Confirmed { value: 4572.0 },
                max_feed_x_mm_min: None,
                max_feed_y_mm_min: None,
                max_feed_z_mm_min: None,
                max_accel_x_mm_s2: None,
                max_accel_y_mm_s2: None,
                max_accel_z_mm_s2: None,
                max_jerk_mm_s3: None,
            },
            spindle: SpindleConfig {
                kind: SpindleKind::Vfd,
                min_rpm: MeasuredValue::Placeholder {
                    value: 6000,
                    note: "Profil de repli simulation uniquement".to_owned(),
                },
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
                approach_feed_mm_min: MeasuredValue::Placeholder {
                    value: 300.0,
                    note: "Profil de repli simulation uniquement".to_owned(),
                },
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
            park_position_mm: Some(Point3Mm {
                x: 300.0,
                y: 1100.0,
                z: 120.0,
            }),
            tool_change_position_mm: Some(Point3Mm {
                x: 300.0,
                y: 80.0,
                z: 120.0,
            }),
            fixed_stops: Vec::new(),
        },
        workflow: WorkflowPolicy {
            guided_setup_by_default: true,
            require_xy_homing: true,
            default_xy_origin: XyOriginStrategy::StockFrontLeft,
            default_z_surface: ZReferenceSurface::Spoilboard,
            default_z_method: ZEstablishmentMethod::MotorizedZPlate,
            post_probe_retract: PostProbeRetract::SafeZ,
            pre_job_actions: vec![
                WorkflowAction::VerifyHomingXy,
                WorkflowAction::VerifyXyOrigin,
                WorkflowAction::EstablishZReference {
                    method: ZEstablishmentMethod::MotorizedZPlate,
                },
                WorkflowAction::ConfirmToolAndFixtures,
            ],
            tool_change_actions: default_tool_change_actions(),
            post_job_actions: vec![
                WorkflowAction::StopSpindleVfd,
                WorkflowAction::SafeRetractZ,
                WorkflowAction::MoveToPark,
                WorkflowAction::StopDustExtraction,
            ],
        },
    }
}
