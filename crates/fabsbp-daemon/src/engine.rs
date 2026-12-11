//! Deterministic `M8` (`R-010`) job execution engine running on `FakeV2xxController`
//! and `FakeSpindleModbus` (`LEVEL 0 — OFFLINE ONLY`).
//!
//! Explicitly separates the five state domains, distinguishes controller ring-buffer
//! acceptance (`ACK6`) from physical step confirmation (`ST50`), enforces permanent
//! soft limits and work-origin-shifted envelope bounds, writes a crash-tolerant
//! NDJSON `AppendJournal` (`M6`), updates plan-based `RuntimeEtaSnapshot` (`M7`),
//! and reconciles pause/manual-intervention/fault scenarios into safe recovery plans.

use crate::preflight::{
    check_machine_target_soft_limits, evaluate_preflight, PreflightReport, SoftLimitViolation,
    SoftLimitsConfig,
};
use fabsbp_core::{
    Axis, ControllerConnection, ControllerState, EventId, ExecutionLifecycle, ExecutionState,
    HardwareAuthorityLevel, JobSetupState, MachineState, Point3Mm, ProgramState, TrustLevel,
    ZEstablishmentMethod, ZReferenceSurface,
};
use fabsbp_journal::{
    load_journal, plan_recovery, AppendJournal, ExecutionCheckpoint, FailureClass, JobIdentity,
    JournalRecordKind, RecoveryPlan,
};
use fabsbp_profile::{
    apply_invalidation, evaluate_job_setup, resolve_requirements, JobSetupOverride,
    JobSetupRequirements, MachineProfile, TrustInvalidationEvent,
};
use fabsbp_protocol::fake::{
    FakeSpindleModbus, FakeV2xxController, InjectedFault, V2xxByteTransport,
};
use fabsbp_protocol::motion_planner::{validate_contour_config, ContourConfig};
use fabsbp_protocol::spindle_modbus::{
    decode_read_rpm_response, decode_write_rpm_ack, encode_read_rpm_request,
    encode_write_rpm_request, SPINDLE_MODBUS_SLAVE,
};
use fabsbp_protocol::stepgen::{
    encode_arc_steps, encode_linear_steps, mm_to_steps, steps_to_mm, V2XX_CUT_BLOCK_LEN,
    V2XX_RAPID_BLOCK_LEN,
};
use fabsbp_protocol::v2xx::{output_bits, HardwareStopCondition, V2xxControlCommand, V2xxStatus50};
use fabsbp_protocol::ProtocolError;
use fabsbp_sbp::{
    compute_runtime_eta, estimate_plan_timeline, ExecutionEventKind, ExecutionPlan, JobTimeline,
    RuntimeEtaSnapshot, SpindleIntent, TimingAssumptions,
};
use serde::{Deserialize, Serialize};
use std::path::Path;
use thiserror::Error;

/// Errors returned by the `M8` execution engine state machine.
#[derive(Debug, Error)]
pub enum EngineError {
    #[error("aucune tâche n'est chargée dans le moteur")]
    NoJobLoaded,
    #[error("transition refusée dans l'état {:?} : {reason}", .lifecycle)]
    InvalidTransition {
        lifecycle: ExecutionLifecycle,
        reason: String,
    },
    #[error("prévol échoué ({} blocage(s)) : {}", .blockers.len(), .blockers.join(" ; "))]
    PreflightBlocked { blockers: Vec<String> },
    #[error("reprise directe refusée après déplacement manuel en pause : préparez la ré-entrée (SafeZ -> XY -> Z)")]
    ReentryRequiredAfterManualJog,
    #[error("{}", .0.message)]
    SoftLimit(SoftLimitViolation),
    #[error("erreur protocole contrôleur : {0}")]
    Protocol(#[from] ProtocolError),
    #[error("erreur journal durable : {0}")]
    Journal(#[from] fabsbp_journal::JournalError),
    #[error("arrêt sécurité matériel (IN4 Stop) détecté sur le contrôleur")]
    HardwareStopInputIn4,
}

/// Summary of one execution step emitted by `SimulationEngine::step_next_event`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StepOutcome {
    pub event_id: EventId,
    pub source_line: usize,
    pub blocks_sent: usize,
    pub lifecycle: ExecutionLifecycle,
    pub confirmed_position_mm: Point3Mm,
    pub progress_pct: f64,
    pub note: String,
}

/// Complete deterministic snapshot of the `M8` simulation engine.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EngineTelemetry {
    pub lifecycle: ExecutionLifecycle,
    pub feed_override_pct: u16,
    pub manual_jog_during_pause: bool,
    pub reentry_verified: bool,
    pub blocks_buffered_total: u64,
    pub blocks_confirmed_total: u64,
    pub spindle_rpm_confirmed: Option<u16>,
    pub work_origin_machine_mm: Point3Mm,
    pub program_state: ProgramState,
    pub controller_state: ControllerState,
    pub machine_state: MachineState,
    pub job_setup_state: JobSetupState,
    pub execution_state: ExecutionState,
    pub eta: Option<RuntimeEtaSnapshot>,
}

/// Complete `M8` execution engine backed by `FakeV2xxController` and `FakeSpindleModbus`.
pub struct SimulationEngine {
    pub controller: FakeV2xxController,
    pub spindle: FakeSpindleModbus,
    profile: MachineProfile,
    limits: SoftLimitsConfig,
    contour_config: ContourConfig,
    plan: Option<ExecutionPlan>,
    timeline: Option<JobTimeline>,
    journal: Option<AppendJournal>,
    identity: Option<JobIdentity>,
    next_event_idx: usize,
    clock_ms: u64,
    elapsed_active_s: f64,
    paused_s: f64,
    feed_override_pct: u16,
    work_origin_machine_mm: Point3Mm,
    current_work_steps: [i32; 3],
    program_state: ProgramState,
    controller_state: ControllerState,
    machine_state: MachineState,
    job_setup_state: JobSetupState,
    execution_state: ExecutionState,
    pause_checkpoint: Option<ExecutionCheckpoint>,
    pause_pose_mm: Option<Point3Mm>,
    manual_jog_during_pause: bool,
    reentry_verified: bool,
    blocks_buffered_total: u64,
    blocks_confirmed_total: u64,
    spindle_rpm_confirmed: Option<u16>,
    last_fault_class: Option<FailureClass>,
}

impl SimulationEngine {
    /// Creates a strictly offline (`LEVEL 0`) simulation engine connected to `FakeV2xxController`.
    pub fn new(profile: MachineProfile) -> Self {
        let limits = SoftLimitsConfig::from_profile(&profile);
        let mut engine = Self {
            controller: FakeV2xxController::default(),
            spindle: FakeSpindleModbus::default(),
            profile,
            limits,
            contour_config: ContourConfig::default(),
            plan: None,
            timeline: None,
            journal: None,
            identity: None,
            next_event_idx: 0,
            clock_ms: 0,
            elapsed_active_s: 0.0,
            paused_s: 0.0,
            feed_override_pct: 100,
            work_origin_machine_mm: Point3Mm::default(),
            current_work_steps: [0, 0, 0],
            program_state: fabsbp_sbp::initial_program_state(),
            controller_state: ControllerState::default(),
            machine_state: MachineState::default(),
            job_setup_state: fabsbp_profile::default_setup_state(),
            execution_state: ExecutionState::default(),
            pause_checkpoint: None,
            pause_pose_mm: None,
            manual_jog_during_pause: false,
            reentry_verified: false,
            blocks_buffered_total: 0,
            blocks_confirmed_total: 0,
            spindle_rpm_confirmed: None,
            last_fault_class: None,
        };
        engine.refresh_setup_state(None);
        engine.sync_controller_status_from_fake();
        engine
    }

    /// Re-identifies an unstarted journal before publishing a new contour setting.
    pub fn set_contour_config(
        &mut self,
        config: ContourConfig,
        journal_path: &Path,
    ) -> Result<bool, EngineError> {
        if self.contour_config == config {
            return Ok(false);
        }
        let mut rotated = false;
        match self.execution_state.lifecycle {
            ExecutionLifecycle::Loaded | ExecutionLifecycle::PreflightFailed => {
                if let Some(mut identity) = self.identity.clone() {
                    identity.contour_mode = Some(config.mode.journal_tag());
                    identity.contour_tolerance_um = config.mode.tolerance_um();
                    identity.arc_chord_tolerance_um = config.chord_tolerance_um();
                    self.journal = Some(AppendJournal::create_exclusive(
                        journal_path,
                        &identity,
                        self.clock_ms,
                    )?);
                    self.identity = Some(identity);
                    rotated = true;
                }
            }
            ExecutionLifecycle::Idle
            | ExecutionLifecycle::Completed
            | ExecutionLifecycle::Aborted
            | ExecutionLifecycle::Faulted => {}
            lifecycle => {
                return Err(EngineError::InvalidTransition {
                    lifecycle,
                    reason: "contour verrouillé pendant l’exécution".to_owned(),
                })
            }
        }
        self.contour_config = config;
        Ok(rotated)
    }

    /// Returns a reference to the active `MachineProfile`.
    #[must_use]
    pub fn profile(&self) -> &MachineProfile {
        &self.profile
    }

    /// Resolves effective setup requirements for the active profile and optional per-job override.
    #[must_use]
    pub fn resolved_requirements(
        &self,
        job_override: Option<&JobSetupOverride>,
    ) -> JobSetupRequirements {
        resolve_requirements(&self.profile, job_override)
    }

    /// Re-evaluates `JobSetupState` against the active profile and optional per-job override.
    pub fn refresh_setup_state(&mut self, job_override: Option<&JobSetupOverride>) {
        let req = resolve_requirements(&self.profile, job_override);
        self.job_setup_state = evaluate_job_setup(&self.profile, &req, &self.machine_state);
    }

    /// Replaces the active `MachineProfile`, updating soft limits and invalidating physical trust
    /// if the profile identity or revision changed.
    pub fn set_profile(&mut self, profile: MachineProfile) {
        let changed = self.profile.id != profile.id || self.profile.revision != profile.revision;
        self.limits = SoftLimitsConfig::from_profile(&profile);
        self.profile = profile;
        if changed {
            apply_invalidation(
                &mut self.machine_state,
                TrustInvalidationEvent::ProfileRevisionChanged,
            );
        }
        self.refresh_setup_state(None);
    }

    /// Loads an `ExecutionPlan` and optionally opens an on-disk durable `AppendJournal`.
    pub fn load_job(
        &mut self,
        job_id: impl Into<String>,
        plan: ExecutionPlan,
        journal_path: Option<&Path>,
    ) -> Result<(), EngineError> {
        let timeline = estimate_plan_timeline(&plan, TimingAssumptions::default());
        let identity = JobIdentity {
            job_id: job_id.into(),
            source_sha256: plan.source_sha256.clone(),
            plan_sha256: plan.plan_sha256.clone(),
            compiler_version: plan.compiler_version.clone(),
            profile_id: self.profile.id.clone(),
            profile_revision: self.profile.revision,
            profile_sha256: Some(fabsbp_profile::profile_sha256(&self.profile)),
            contour_mode: Some(self.contour_config.mode.journal_tag()),
            contour_tolerance_um: self.contour_config.mode.tolerance_um(),
            arc_chord_tolerance_um: self.contour_config.chord_tolerance_um(),
            authority_at_start: HardwareAuthorityLevel::Level0OfflineOnly,
        };

        self.journal = match journal_path {
            Some(path) => Some(AppendJournal::create_exclusive(
                path,
                &identity,
                self.clock_ms,
            )?),
            None => None,
        };

        self.execution_state = ExecutionState {
            lifecycle: ExecutionLifecycle::Loaded,
            job_id: Some(identity.job_id.clone()),
            plan_hash: Some(plan.plan_sha256.clone()),
            last_sent_event: None,
            last_acknowledged_event: None,
            last_confirmed_event: None,
            total_events: plan.events.len() as u64,
        };
        self.program_state = fabsbp_sbp::initial_program_state();
        self.next_event_idx = 0;
        self.elapsed_active_s = 0.0;
        self.paused_s = 0.0;
        self.pause_checkpoint = None;
        self.pause_pose_mm = None;
        self.manual_jog_during_pause = false;
        self.reentry_verified = false;
        self.last_fault_class = None;
        self.identity = Some(identity);
        self.plan = Some(plan);
        self.timeline = Some(timeline);
        Ok(())
    }

    /// Simulates XY machine homing (`IN2`/`IN3` switches): moves physical head to machine `(0, 0)`
    /// while preserving any active XY work origin offset.
    pub fn simulate_machine_homing_xy(&mut self) {
        self.machine_state
            .homed_axes
            .insert(Axis::X, TrustLevel::Trusted);
        self.machine_state
            .homed_axes
            .insert(Axis::Y, TrustLevel::Trusted);
        self.machine_state.estop_active = Some(false);
        self.machine_state.spindle_physically_stopped_known = true;

        let cur_z = steps_to_mm(self.current_work_steps).z;
        let work_at_home = Point3Mm {
            x: -self.work_origin_machine_mm.x,
            y: -self.work_origin_machine_mm.y,
            z: cur_z,
        };
        self.write_controller_work_steps(mm_to_steps(work_at_home));
    }

    /// Sets the active XY work origin in absolute machine coordinates (`mm`) while keeping
    /// the physical spindle head strictly immobile (updates controller work registers via `0x81`).
    pub fn set_work_origin_xy(&mut self, origin_machine_mm: Point3Mm) {
        let cur_work = steps_to_mm(self.current_work_steps);
        let phys_machine_x = self.work_origin_machine_mm.x + cur_work.x;
        let phys_machine_y = self.work_origin_machine_mm.y + cur_work.y;

        self.work_origin_machine_mm = Point3Mm {
            x: origin_machine_mm.x,
            y: origin_machine_mm.y,
            z: 0.0,
        };
        self.machine_state.trust_xy_work_origin();

        let next_work = Point3Mm {
            x: phys_machine_x - self.work_origin_machine_mm.x,
            y: phys_machine_y - self.work_origin_machine_mm.y,
            z: cur_work.z,
        };
        self.write_controller_work_steps(mm_to_steps(next_work));
    }

    /// Sets strictly ONE horizontal work-origin axis (`Axis::X` or `Axis::Y`), preserving
    /// physical position and the independent trust state of the other axis (`AUD-103`).
    pub fn set_work_origin_axis(&mut self, axis: Axis, position_machine_mm: f64) {
        let cur_work = steps_to_mm(self.current_work_steps);
        let phys_machine_x = self.work_origin_machine_mm.x + cur_work.x;
        let phys_machine_y = self.work_origin_machine_mm.y + cur_work.y;

        match axis {
            Axis::X => self.work_origin_machine_mm.x = position_machine_mm,
            Axis::Y => self.work_origin_machine_mm.y = position_machine_mm,
            Axis::Z => return,
        }
        self.machine_state.trust_work_origin_axis(axis);

        let next_work = Point3Mm {
            x: phys_machine_x - self.work_origin_machine_mm.x,
            y: phys_machine_y - self.work_origin_machine_mm.y,
            z: cur_work.z,
        };
        self.write_controller_work_steps(mm_to_steps(next_work));
    }

    fn write_controller_work_steps(&mut self, steps: [i32; 3]) {
        let cmd =
            V2xxControlCommand::WriteAxisPositions([steps[0], steps[1], steps[2], 0, 0, 0, 0, 0])
                .encode();
        let _ = self.controller.exchange_control(&cmd);
        self.current_work_steps = steps;
        self.sync_controller_status_from_fake();
    }

    /// Sets the explicit Z reference surface (`StockTop` vs `Spoilboard`) and method.
    pub fn set_z_reference(&mut self, surface: ZReferenceSurface, method: ZEstablishmentMethod) {
        self.machine_state.z_reference_surface = Some(surface);
        self.machine_state.z_establishment_method = Some(method);
        self.machine_state.z_reference_trust = TrustLevel::Trusted;
    }

    /// Explicitly invalidates Z reference trust while preserving XY work origin (`R-031`).
    pub fn invalidate_z_reference(&mut self, reason: &str) {
        self.machine_state.z_reference_trust = TrustLevel::Invalidated {
            reason: reason.to_owned(),
        };
    }

    /// Marks tool and fixture checks explicitly confirmed by the operator.
    pub fn confirm_tool_and_fixture(&mut self) {
        self.machine_state.tool_confirmed = true;
        self.machine_state.fixture_confirmed = true;
    }

    /// Evaluates strict preflight checks (profile, setup trust, Z surface, shifted envelope).
    pub fn run_preflight(
        &mut self,
        job_override: Option<&JobSetupOverride>,
    ) -> Result<PreflightReport, EngineError> {
        let plan = self.plan.as_ref().ok_or(EngineError::NoJobLoaded)?;
        let mut report = evaluate_preflight(
            &self.profile,
            plan,
            &self.machine_state,
            self.work_origin_machine_mm,
            job_override,
            self.limits,
        );
        report
            .blockers
            .extend(validate_contour_config(&self.contour_config, None));
        report.passed = report.blockers.is_empty();
        self.job_setup_state = report.setup_state.clone();
        if !report.passed && self.execution_state.lifecycle == ExecutionLifecycle::Loaded {
            self.execution_state.lifecycle = ExecutionLifecycle::PreflightFailed;
        } else if report.passed
            && self.execution_state.lifecycle == ExecutionLifecycle::PreflightFailed
        {
            self.execution_state.lifecycle = ExecutionLifecycle::Loaded;
        }
        Ok(report)
    }

    pub(crate) fn needs_fresh_run(&self) -> bool {
        let state = &self.execution_state;
        match state.lifecycle {
            ExecutionLifecycle::Completed | ExecutionLifecycle::Aborted => true,
            ExecutionLifecycle::Loaded | ExecutionLifecycle::PreflightFailed => {
                state.last_sent_event.is_some()
                    || self.identity.as_ref().is_some_and(|id| {
                        id.contour_mode != Some(self.contour_config.mode.journal_tag())
                            || id.contour_tolerance_um != self.contour_config.mode.tolerance_um()
                            || id.arc_chord_tolerance_um != self.contour_config.chord_tolerance_um()
                    })
            }
            _ => false,
        }
    }

    /// Starts execution of the loaded plan only if strict preflight passes completely.
    pub fn start_job(
        &mut self,
        job_override: Option<&JobSetupOverride>,
    ) -> Result<(), EngineError> {
        if self.plan.is_none() {
            return Err(EngineError::NoJobLoaded);
        }
        if !matches!(
            self.execution_state.lifecycle,
            ExecutionLifecycle::Loaded | ExecutionLifecycle::PreflightFailed
        ) {
            return Err(EngineError::InvalidTransition {
                lifecycle: self.execution_state.lifecycle,
                reason: "démarrage réservé à un job chargé".into(),
            });
        }
        let report = self.run_preflight(job_override)?;
        if !report.passed {
            return Err(EngineError::PreflightBlocked {
                blockers: report.blockers,
            });
        }
        self.execution_state.lifecycle = ExecutionLifecycle::Running;
        self.sync_controller_status_from_fake();
        Ok(())
    }

    /// Adjusts live cutting feed override (`20..=150%`), logged to the durable journal.
    pub fn set_feed_override(&mut self, pct: u16) -> Result<u16, EngineError> {
        let clamped = pct.clamp(20, 150);
        self.feed_override_pct = clamped;
        self.append_journal(JournalRecordKind::FeedOverrideChanged(clamped), false)?;
        Ok(clamped)
    }

    /// Injects a deterministic controller fault into `FakeV2xxController`.
    pub fn inject_fault(&mut self, fault: InjectedFault) {
        self.controller.injected_fault = fault;
    }

    /// Executes the next single semantic event from the compiled `ExecutionPlan`.
    pub fn step_next_event(&mut self) -> Result<Option<StepOutcome>, EngineError> {
        if self.execution_state.lifecycle != ExecutionLifecycle::Running {
            return Err(EngineError::InvalidTransition {
                lifecycle: self.execution_state.lifecycle,
                reason: "le moteur doit être en état Running pour avancer".to_owned(),
            });
        }

        let (total_events, ev) = {
            let Some(plan) = self.plan.as_ref() else {
                return Err(EngineError::NoJobLoaded);
            };
            let total = plan.events.len();
            if self.next_event_idx >= total {
                self.finish_job()?;
                return Ok(None);
            }
            (total, plan.events[self.next_event_idx].clone())
        };
        let step_result = self.execute_single_event(&ev);
        match step_result {
            Ok((blocks_sent, note, entered_pause)) => {
                if let Some(tl) = &self.timeline {
                    if let Some(entry) = tl.entries.get(self.next_event_idx) {
                        self.elapsed_active_s += entry.planned_duration_s;
                        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                        let dt_ms = (entry.planned_duration_s * 1_000.0).round() as u64;
                        self.clock_ms = self.clock_ms.saturating_add(dt_ms.max(10));
                    }
                }
                self.next_event_idx += 1;

                if matches!(ev.kind, ExecutionEventKind::ProgramEnd)
                    || self.next_event_idx >= total_events
                {
                    self.finish_job()?;
                } else if entered_pause {
                    self.enter_confirmed_pause()?;
                } else if self.next_event_idx % 20 == 0 {
                    self.emit_checkpoint("periodic")?;
                }

                let progress_pct = self.current_eta().map_or(0.0, |e| e.progress_pct);
                Ok(Some(StepOutcome {
                    event_id: ev.id,
                    source_line: ev.span.line,
                    blocks_sent,
                    lifecycle: self.execution_state.lifecycle,
                    confirmed_position_mm: steps_to_mm(self.current_work_steps),
                    progress_pct,
                    note,
                }))
            }
            Err(err) => {
                self.handle_execution_fault(&err)?;
                Err(err)
            }
        }
    }

    /// Runs the engine until completion, programmed pause, or fault (bounded by `max_steps`).
    pub fn run_until_stop(&mut self, max_steps: usize) -> Result<Vec<StepOutcome>, EngineError> {
        let mut out = Vec::new();
        for _ in 0..max_steps {
            if self.execution_state.lifecycle != ExecutionLifecycle::Running {
                break;
            }
            match self.step_next_event()? {
                Some(outcome) => out.push(outcome),
                None => break,
            }
        }
        Ok(out)
    }

    /// Requests a clean operator pause (`PauseRequested -> drain -> PauseConfirmed`).
    pub fn request_pause(&mut self) -> Result<(), EngineError> {
        if self.execution_state.lifecycle != ExecutionLifecycle::Running {
            return Err(EngineError::InvalidTransition {
                lifecycle: self.execution_state.lifecycle,
                reason: "pause demandée hors exécution active".to_owned(),
            });
        }
        self.execution_state.lifecycle = ExecutionLifecycle::PauseRequested;
        self.append_journal(JournalRecordKind::PauseRequested, false)?;
        self.enter_confirmed_pause()
    }

    /// Performs a bounded manual jog during a confirmed pause, locking direct resume.
    pub fn manual_jog_while_paused(&mut self, delta_mm: Point3Mm) -> Result<Point3Mm, EngineError> {
        if !matches!(
            self.execution_state.lifecycle,
            ExecutionLifecycle::PauseConfirmed | ExecutionLifecycle::ManualIntervention
        ) {
            return Err(EngineError::InvalidTransition {
                lifecycle: self.execution_state.lifecycle,
                reason: "jog manuel autorisé uniquement en PauseConfirmed ou ManualIntervention"
                    .to_owned(),
            });
        }

        let cur_work_mm = steps_to_mm(self.current_work_steps);
        let target_work_mm = Point3Mm {
            x: cur_work_mm.x + delta_mm.x,
            y: cur_work_mm.y + delta_mm.y,
            z: cur_work_mm.z + delta_mm.z,
        };
        let target_machine_mm = self.work_to_machine(target_work_mm);
        check_machine_target_soft_limits(target_machine_mm, &self.machine_state, self.limits)
            .map_err(EngineError::SoftLimit)?;

        let target_steps = mm_to_steps(target_work_mm);
        let delta_steps = [
            target_steps[0] - self.current_work_steps[0],
            target_steps[1] - self.current_work_steps[1],
            target_steps[2] - self.current_work_steps[2],
        ];
        self.stream_blocks(
            &encode_linear_steps(
                delta_steps,
                self.profile.capabilities.motion_limits.max_jog_xy.value(),
                V2XX_RAPID_BLOCK_LEN,
                HardwareStopCondition::NONE,
            )?,
            V2XX_RAPID_BLOCK_LEN,
        )?;

        self.execution_state.lifecycle = ExecutionLifecycle::ManualIntervention;
        self.manual_jog_during_pause = true;
        self.reentry_verified = false;
        self.append_journal(JournalRecordKind::ManualInterventionDuringPause, true)?;
        self.emit_checkpoint("manual-jog")?;
        Ok(steps_to_mm(self.current_work_steps))
    }

    /// Reconciles physical position back to the pause pose (`SafeZ -> XY -> Z`) before resume.
    pub fn prepare_reentry(&mut self) -> Result<(), EngineError> {
        if !matches!(
            self.execution_state.lifecycle,
            ExecutionLifecycle::PauseConfirmed | ExecutionLifecycle::ManualIntervention
        ) {
            return Err(EngineError::InvalidTransition {
                lifecycle: self.execution_state.lifecycle,
                reason: "préparation de ré-entrée impossible dans cet état".to_owned(),
            });
        }
        self.execution_state.lifecycle = ExecutionLifecycle::ResumePreparation;

        if let Some(target_pose) = self.pause_pose_mm {
            let safe_z = self
                .plan
                .as_ref()
                .and_then(|p| p.metadata_hints.declared_safe_z_mm)
                .unwrap_or(10.0)
                .max(target_pose.z);

            // Step 1: Retract to SafeZ
            let cur = steps_to_mm(self.current_work_steps);
            self.jog_work_to(Point3Mm { z: safe_z, ..cur })?;
            // Step 2: Return to pause XY at SafeZ
            self.jog_work_to(Point3Mm {
                x: target_pose.x,
                y: target_pose.y,
                z: safe_z,
            })?;
            // Step 3: Controlled descent back to pause Z
            self.jog_work_to(target_pose)?;
        }

        self.reentry_verified = true;
        self.emit_checkpoint("reentry-ready")?;
        Ok(())
    }

    /// Resumes execution after a confirmed pause (refuses direct resume after unverified jog).
    pub fn resume_job(&mut self) -> Result<(), EngineError> {
        if self.manual_jog_during_pause && !self.reentry_verified {
            return Err(EngineError::ReentryRequiredAfterManualJog);
        }
        if !matches!(
            self.execution_state.lifecycle,
            ExecutionLifecycle::PauseConfirmed | ExecutionLifecycle::ResumePreparation
        ) {
            return Err(EngineError::InvalidTransition {
                lifecycle: self.execution_state.lifecycle,
                reason: "reprise impossible dans cet état".to_owned(),
            });
        }

        // Restore spindle output if it was commanded on before pause.
        if self.program_state.spindle_commanded_on {
            let cmd = V2xxControlCommand::SetOutputs {
                low: output_bits::OUT1_SPINDLE | output_bits::OUT4_AUX,
                high: 0,
            }
            .encode();
            let _ = self.controller.exchange_control(&cmd)?;
        }

        self.manual_jog_during_pause = false;
        self.reentry_verified = false;
        self.execution_state.lifecycle = ExecutionLifecycle::Running;
        self.append_journal(JournalRecordKind::Resumed, true)?;
        self.sync_controller_status_from_fake();
        Ok(())
    }

    /// Performs a clean controlled abort (`0xC0`, `0xFB`, `0xF0 00 00`) and journals it.
    pub fn abort_job(&mut self) -> Result<(), EngineError> {
        let _ = self.controller.drain_motion_buffer();
        let _ = self
            .controller
            .exchange_control(&V2xxControlCommand::Raw6([0xC0, 0, 0, 0, 0, 0xFF]).encode());
        let _ = self.controller.exchange_control(
            &V2xxControlCommand::Raw6([0xFB, 0xFF, 0xFF, 0x15, 0xF0, 0x00]).encode(),
        );
        let _ = self
            .controller
            .exchange_control(&V2xxControlCommand::SetOutputs { low: 0, high: 0 }.encode());
        self.program_state.spindle_commanded_on = false;
        self.machine_state.spindle_physically_stopped_known = true;
        self.execution_state.lifecycle = ExecutionLifecycle::Aborted;
        self.append_journal(JournalRecordKind::Aborted, true)?;
        self.sync_controller_status_from_fake();
        Ok(())
    }

    /// Reloads a durable NDJSON journal from disk and builds a safe `RecoveryPlan` (`M6`).
    pub fn plan_recovery_from_disk(
        &self,
        journal_path: &Path,
        failure_class: FailureClass,
    ) -> Result<RecoveryPlan, EngineError> {
        let plan = self.plan.as_ref().ok_or(EngineError::NoJobLoaded)?;
        let base_id = self.identity.as_ref().ok_or(EngineError::NoJobLoaded)?;
        let current_identity = JobIdentity {
            profile_id: self.profile.id.clone(),
            profile_revision: self.profile.revision,
            profile_sha256: Some(fabsbp_profile::profile_sha256(&self.profile)),
            ..base_id.clone()
        };
        let summary = load_journal(journal_path)?;
        let recovery = plan_recovery(
            plan,
            &current_identity,
            &summary,
            failure_class,
            &self.machine_state,
            0.0,
        )?;
        Ok(recovery)
    }

    /// Computes live `RuntimeEtaSnapshot` (`M7`) reflecting confirmed progress and override.
    pub fn current_eta(&self) -> Option<RuntimeEtaSnapshot> {
        let timeline = self.timeline.as_ref()?;
        let completed_idx = self.next_event_idx.checked_sub(1);
        Some(compute_runtime_eta(
            timeline,
            completed_idx,
            self.elapsed_active_s,
            self.paused_s,
            self.feed_override_pct,
            None,
        ))
    }

    /// Returns a complete read-only telemetry snapshot of the simulation engine.
    pub fn telemetry(&self) -> EngineTelemetry {
        EngineTelemetry {
            lifecycle: self.execution_state.lifecycle,
            feed_override_pct: self.feed_override_pct,
            manual_jog_during_pause: self.manual_jog_during_pause,
            reentry_verified: self.reentry_verified,
            blocks_buffered_total: self.blocks_buffered_total,
            blocks_confirmed_total: self.blocks_confirmed_total,
            spindle_rpm_confirmed: self.spindle_rpm_confirmed,
            work_origin_machine_mm: self.work_origin_machine_mm,
            program_state: self.program_state.clone(),
            controller_state: self.controller_state.clone(),
            machine_state: self.machine_state.clone(),
            job_setup_state: self.job_setup_state.clone(),
            execution_state: self.execution_state.clone(),
            eta: self.current_eta(),
        }
    }

    /// Returns the last classified failure cause if the engine faulted.
    pub const fn last_fault_class(&self) -> Option<FailureClass> {
        self.last_fault_class
    }

    /// Returns the number of events confirmed so far in the loaded plan.
    pub const fn completed_event_index(&self) -> usize {
        self.next_event_idx
    }

    /// Returns the active compiled timeline if a job is loaded.
    pub fn timeline(&self) -> Option<&JobTimeline> {
        self.timeline.as_ref()
    }

    /// Returns the active compiled `ExecutionPlan` if a job is loaded.
    pub fn plan(&self) -> Option<&ExecutionPlan> {
        self.plan.as_ref()
    }

    /// Returns the deterministic engine simulation clock in milliseconds.
    #[must_use]
    pub const fn clock_ms(&self) -> u64 {
        self.clock_ms
    }

    /// Returns the current physical machine pose in millimetres (`work_origin + work_pose`).
    #[must_use]
    pub fn current_machine_pose_mm(&self) -> Point3Mm {
        self.work_to_machine(steps_to_mm(self.current_work_steps))
    }

    /// Moves to explicit absolute machine coordinates (`mm`), lifting Z safely first.
    pub fn move_to_machine_pose(
        &mut self,
        target_machine_mm: Point3Mm,
    ) -> Result<Point3Mm, EngineError> {
        let target_work = Point3Mm {
            x: target_machine_mm.x - self.work_origin_machine_mm.x,
            y: target_machine_mm.y - self.work_origin_machine_mm.y,
            z: target_machine_mm.z,
        };
        let res = self.go_to_work(target_work, true)?;
        self.clock_ms = self.clock_ms.saturating_add(250);
        Ok(res)
    }

    /// Stops the simulated VFD spindle and confirms stopped state.
    pub fn stop_spindle_simulated(&mut self) {
        self.spindle_rpm_confirmed = Some(0);
        self.machine_state.spindle_physically_stopped_known = true;
        self.clock_ms = self.clock_ms.saturating_add(100);
        self.sync_controller_status_from_fake();
    }

    /// Invalidates Z reference & tool confirmation for a tool change while preserving XY trust.
    pub fn trigger_tool_change(&mut self) -> Result<(), EngineError> {
        if matches!(
            self.execution_state.lifecycle,
            ExecutionLifecycle::Running | ExecutionLifecycle::PauseRequested
        ) {
            return Err(EngineError::InvalidTransition {
                lifecycle: self.execution_state.lifecycle,
                reason:
                    "changement d'outil refusé pendant une coupe active (mettre en pause d'abord)"
                        .to_owned(),
            });
        }
        apply_invalidation(&mut self.machine_state, TrustInvalidationEvent::ToolChange);
        self.spindle_rpm_confirmed = Some(0);
        self.machine_state.spindle_physically_stopped_known = true;
        self.clock_ms = self.clock_ms.saturating_add(100);
        self.append_journal(
            JournalRecordKind::ToolChangeInvalidatedZ {
                reason: "changement d'outil : Z0 invalidé, XY conservé".to_owned(),
            },
            true,
        )?;
        self.sync_controller_status_from_fake();
        Ok(())
    }

    /// Appends a timestamped structured workflow step entry to the durable job journal if open.
    pub fn log_workflow_step(
        &mut self,
        sequence: &str,
        step_index: usize,
        action: &str,
        detail: &str,
    ) -> u64 {
        self.clock_ms = self.clock_ms.saturating_add(100);
        let ts = self.clock_ms;
        let _ = self.append_journal(
            JournalRecordKind::WorkflowStepExecuted {
                sequence: sequence.to_owned(),
                step_index,
                action: action.to_owned(),
                detail: detail.to_owned(),
            },
            false,
        );
        ts
    }

    /// Moves to explicit work coordinates (outside active cutting), respecting soft limits.
    pub fn go_to_work(
        &mut self,
        target_work_mm: Point3Mm,
        safe_z_first: bool,
    ) -> Result<Point3Mm, EngineError> {
        if matches!(
            self.execution_state.lifecycle,
            ExecutionLifecycle::Running | ExecutionLifecycle::PauseRequested
        ) {
            return Err(EngineError::InvalidTransition {
                lifecycle: self.execution_state.lifecycle,
                reason: "GoTo refusé pendant une exécution active".to_owned(),
            });
        }
        let target_mach = self.work_to_machine(target_work_mm);
        check_machine_target_soft_limits(target_mach, &self.machine_state, self.limits)
            .map_err(EngineError::SoftLimit)?;

        if safe_z_first {
            let safe_z = self
                .plan
                .as_ref()
                .and_then(|p| p.metadata_hints.declared_safe_z_mm)
                .unwrap_or(20.0)
                .max(target_work_mm.z);
            let cur = steps_to_mm(self.current_work_steps);
            self.jog_work_to(Point3Mm { z: safe_z, ..cur })?;
            self.jog_work_to(Point3Mm {
                x: target_work_mm.x,
                y: target_work_mm.y,
                z: safe_z,
            })?;
        }
        self.jog_work_to(target_work_mm)?;
        if matches!(
            self.execution_state.lifecycle,
            ExecutionLifecycle::PauseConfirmed | ExecutionLifecycle::ManualIntervention
        ) {
            self.execution_state.lifecycle = ExecutionLifecycle::ManualIntervention;
            self.manual_jog_during_pause = true;
            self.reentry_verified = false;
            self.append_journal(JournalRecordKind::ManualInterventionDuringPause, true)?;
        }
        self.sync_controller_status_from_fake();
        Ok(steps_to_mm(self.current_work_steps))
    }

    /// Performs a bounded manual jog when idle/loaded or during a confirmed pause.
    pub fn manual_jog(&mut self, delta_mm: Point3Mm) -> Result<Point3Mm, EngineError> {
        if matches!(
            self.execution_state.lifecycle,
            ExecutionLifecycle::PauseConfirmed | ExecutionLifecycle::ManualIntervention
        ) {
            return self.manual_jog_while_paused(delta_mm);
        }
        if matches!(
            self.execution_state.lifecycle,
            ExecutionLifecycle::Running | ExecutionLifecycle::PauseRequested
        ) {
            return Err(EngineError::InvalidTransition {
                lifecycle: self.execution_state.lifecycle,
                reason: "jog manuel refusé pendant une exécution active".to_owned(),
            });
        }
        let cur = steps_to_mm(self.current_work_steps);
        let target = Point3Mm {
            x: cur.x + delta_mm.x,
            y: cur.y + delta_mm.y,
            z: cur.z + delta_mm.z,
        };
        self.jog_work_to(target)?;
        self.sync_controller_status_from_fake();
        Ok(steps_to_mm(self.current_work_steps))
    }

    /// Clears a faulted state after operator acknowledgement (physical trust stays degraded until re-established).
    pub fn clear_fault_state(&mut self) {
        self.controller.inputs_low &= !fabsbp_protocol::v2xx::input_bits::IN4_STOP;
        self.controller.lifecycle = fabsbp_protocol::fake::DriverLifecycleState::ConnectedIdle;
        self.machine_state.estop_active = Some(false);
        self.last_fault_class = None;
        self.execution_state.lifecycle = if self.plan.is_some() {
            ExecutionLifecycle::Loaded
        } else {
            ExecutionLifecycle::Idle
        };
        self.sync_controller_status_from_fake();
    }

    fn execute_single_event(
        &mut self,
        ev: &fabsbp_sbp::ExecutionEvent,
    ) -> Result<(usize, String, bool), EngineError> {
        self.execution_state.last_sent_event = Some(ev.id);
        let mut blocks_sent = 0_usize;
        let mut entered_pause = false;
        let note;

        match &ev.kind {
            ExecutionEventKind::SetSpeeds {
                move_xy_mm_min,
                move_z_mm_min,
                jog_xy_mm_min,
                jog_z_mm_min,
            } => {
                self.update_modal_speeds(
                    *move_xy_mm_min,
                    *move_z_mm_min,
                    *jog_xy_mm_min,
                    *jog_z_mm_min,
                );
                note = "Vitesses modales mises à jour".to_owned();
            }
            ExecutionEventKind::LinearMove {
                target_mm,
                feed_xy_mm_min,
                ..
            } => {
                let (sent, msg) =
                    self.execute_linear_move(ev.id, *target_mm, *feed_xy_mm_min, true)?;
                blocks_sent = sent;
                note = msg;
            }
            ExecutionEventKind::RapidMove {
                target_mm,
                jog_xy_mm_min,
                ..
            } => {
                let (sent, msg) =
                    self.execute_linear_move(ev.id, *target_mm, *jog_xy_mm_min, false)?;
                blocks_sent = sent;
                note = msg;
            }
            ExecutionEventKind::ArcMove {
                target_mm,
                center_offset_xy_mm,
                clockwise,
                feed_xy_mm_min,
            } => {
                let (sent, msg) = self.execute_arc_move(
                    ev.id,
                    *target_mm,
                    *center_offset_xy_mm,
                    *clockwise,
                    *feed_xy_mm_min,
                )?;
                blocks_sent = sent;
                note = msg;
            }
            ExecutionEventKind::SpindleIntent(intent) => {
                note = self.handle_spindle_intent(intent)?;
            }
            ExecutionEventKind::ProgrammedPause {
                duration_seconds, ..
            } => {
                // Unify OpenSBP semantics across simulation, CLI, and live LEVEL 6 (`INT-AUDIT-02.3`):
                // `PAUSE`, `PAUSE "msg"`, and `PAUSE 0` all trigger an operator pause;
                // only strictly positive `PAUSE <seconds > 0>` is a timed dwell.
                if duration_seconds.is_none_or(|secs| secs <= 0.0) {
                    entered_pause = true;
                    note = "Pause programmée opérateur".to_owned();
                } else {
                    note = format!("Temporisation programmée ({duration_seconds:?} s)");
                }
            }
            ExecutionEventKind::OutputIntent { output, active } => {
                self.program_state.logical_outputs.insert(*output, *active);
                note = format!("Sortie OUT{output} -> {active}");
            }
            ExecutionEventKind::SetupHookIntent { hook } => {
                note = format!("Hook pré-établi ignoré en flux ({hook:?})");
            }
            ExecutionEventKind::SetUnit { unit } => {
                self.program_state.unit = *unit;
                note = format!("Unité {unit:?}");
            }
            ExecutionEventKind::SetDistanceMode { mode } => {
                self.program_state.distance_mode = *mode;
                note = format!("Mode {mode:?}");
            }
            ExecutionEventKind::SetVariable { name, value } => {
                self.program_state.variables.insert(name.clone(), *value);
                note = format!("Variable {name}={value}");
            }
            ExecutionEventKind::AssertUnit { .. }
            | ExecutionEventKind::SetMetadata { .. }
            | ExecutionEventKind::ProgramEnd => {
                note = "Métadonnée / fin de programme".to_owned();
            }
        }

        // Poll `ST50` to confirm physical controller state & detect IN4 Stop.
        self.poll_and_verify_status()?;
        self.execution_state.last_confirmed_event = Some(ev.id);
        self.append_journal(JournalRecordKind::EventConfirmed(ev.id), false)?;
        Ok((blocks_sent, note, entered_pause))
    }

    fn update_modal_speeds(
        &mut self,
        move_xy: Option<f64>,
        move_z: Option<f64>,
        jog_xy: Option<f64>,
        jog_z: Option<f64>,
    ) {
        if let Some(v) = move_xy {
            self.program_state.move_speed_xy_mm_min = Some(v);
        }
        if let Some(v) = move_z {
            self.program_state.move_speed_z_mm_min = Some(v);
        }
        if let Some(v) = jog_xy {
            self.program_state.jog_speed_xy_mm_min = Some(v);
        }
        if let Some(v) = jog_z {
            self.program_state.jog_speed_z_mm_min = Some(v);
        }
    }

    fn execute_linear_move(
        &mut self,
        event_id: EventId,
        target_mm: Point3Mm,
        explicit_feed: Option<f64>,
        is_cutting: bool,
    ) -> Result<(usize, String), EngineError> {
        let target_mach = self.work_to_machine(target_mm);
        check_machine_target_soft_limits(target_mach, &self.machine_state, self.limits)
            .map_err(EngineError::SoftLimit)?;

        let (effective_feed, block_len, label) = if is_cutting {
            let base = explicit_feed
                .or(self.program_state.move_speed_xy_mm_min)
                .unwrap_or(1_500.0);
            let feed = base * (f64::from(self.feed_override_pct) / 100.0);
            (feed, V2XX_CUT_BLOCK_LEN, "Coupe linéaire")
        } else {
            let feed = explicit_feed
                .or(self.program_state.jog_speed_xy_mm_min)
                .unwrap_or(9_144.0);
            (feed, V2XX_RAPID_BLOCK_LEN, "Déplacement rapide")
        };

        let target_steps = mm_to_steps(target_mm);
        let delta = [
            target_steps[0] - self.current_work_steps[0],
            target_steps[1] - self.current_work_steps[1],
            target_steps[2] - self.current_work_steps[2],
        ];
        let blocks = encode_linear_steps(
            delta,
            effective_feed,
            block_len,
            HardwareStopCondition::NONE,
        )?;
        let count = blocks.len();
        self.stream_blocks_for_event(event_id, &blocks, block_len)?;
        self.program_state.logical_position_mm = target_mm;
        Ok((
            count,
            format!("{label} ({count} blocs, {effective_feed:.0} mm/min)"),
        ))
    }

    fn execute_arc_move(
        &mut self,
        event_id: EventId,
        target_mm: Point3Mm,
        center_offset_xy_mm: (f64, f64),
        clockwise: bool,
        explicit_feed: Option<f64>,
    ) -> Result<(usize, String), EngineError> {
        let target_mach = self.work_to_machine(target_mm);
        check_machine_target_soft_limits(target_mach, &self.machine_state, self.limits)
            .map_err(EngineError::SoftLimit)?;
        let base_feed = explicit_feed
            .or(self.program_state.move_speed_xy_mm_min)
            .unwrap_or(1_500.0);
        let effective_feed = base_feed * (f64::from(self.feed_override_pct) / 100.0);
        let blocks = encode_arc_steps(
            self.current_work_steps,
            target_mm,
            center_offset_xy_mm,
            clockwise,
            effective_feed,
            V2XX_CUT_BLOCK_LEN,
        )?;
        let count = blocks.len();
        self.stream_blocks_for_event(event_id, &blocks, V2XX_CUT_BLOCK_LEN)?;
        self.program_state.logical_position_mm = target_mm;
        Ok((
            count,
            format!("Arc CG ({count} blocs, {effective_feed:.0} mm/min)"),
        ))
    }

    fn handle_spindle_intent(&mut self, intent: &SpindleIntent) -> Result<String, EngineError> {
        match intent {
            SpindleIntent::SetSpeed { rpm } => {
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let target_rpm = rpm.clamp(6_000.0, 18_000.0).round() as u16;
                let write_req = encode_write_rpm_request(SPINDLE_MODBUS_SLAVE, target_rpm);
                let ack = self.spindle.exchange(&write_req)?;
                decode_write_rpm_ack(&ack, SPINDLE_MODBUS_SLAVE)?;
                let read_req = encode_read_rpm_request(SPINDLE_MODBUS_SLAVE);
                let resp = self.spindle.exchange(&read_req)?;
                let confirmed = decode_read_rpm_response(&resp, SPINDLE_MODBUS_SLAVE)?;
                self.spindle_rpm_confirmed = Some(confirmed);
                self.program_state.spindle_rpm_commanded = Some(f64::from(confirmed));
                Ok(format!("Broche COM7 Modbus confirmée à {confirmed} tr/min"))
            }
            SpindleIntent::Start => {
                let cmd = V2xxControlCommand::SetOutputs {
                    low: output_bits::OUT1_SPINDLE | output_bits::OUT4_AUX,
                    high: 0,
                }
                .encode();
                let _ = self.controller.exchange_control(&cmd)?;
                self.program_state.spindle_commanded_on = true;
                self.machine_state.spindle_physically_stopped_known = false;
                Ok("Broche simulée démarrée (OUT1+OUT4)".to_owned())
            }
            SpindleIntent::Stop => {
                let cmd = V2xxControlCommand::SetOutputs { low: 0, high: 0 }.encode();
                let _ = self.controller.exchange_control(&cmd)?;
                self.program_state.spindle_commanded_on = false;
                self.machine_state.spindle_physically_stopped_known = true;
                Ok("Broche simulée arrêtée (OUT=0x00)".to_owned())
            }
        }
    }

    fn stream_blocks_for_event(
        &mut self,
        event_id: EventId,
        blocks: &[Vec<u8>],
        block_len: usize,
    ) -> Result<(), EngineError> {
        if blocks.is_empty() {
            return Ok(());
        }
        self.stream_blocks(blocks, block_len)?;
        self.execution_state.last_acknowledged_event = Some(event_id);
        self.append_journal(JournalRecordKind::EventBuffered(event_id), false)?;
        Ok(())
    }

    fn stream_blocks(&mut self, blocks: &[Vec<u8>], block_len: usize) -> Result<(), EngineError> {
        if blocks.is_empty() {
            return Ok(());
        }
        let payload_len = u16::try_from(block_len - 1).unwrap_or(191);
        let cfg = V2xxControlCommand::SetStreamBlockSize { payload_len }.encode();
        let _ = self.controller.exchange_control(&cfg)?;

        for block in blocks {
            // Drain when the 8-slot circular buffer reaches 7/8 slots (matching SB3 flow control).
            if self.controller.buffered_blocks.len() >= 7 {
                self.drain_and_confirm()?;
            }
            let ack = self.controller.send_motion_block(block)?;
            self.blocks_buffered_total += 1;
            self.controller_state.buffer_depth =
                Some(u32::from(8_u8.saturating_sub(ack.free_slots)));
        }
        self.drain_and_confirm()
    }

    fn drain_and_confirm(&mut self) -> Result<(), EngineError> {
        let count = self.controller.buffered_blocks.len() as u64;
        let delivery = self.controller.drain_motion_buffer()?;
        if let fabsbp_protocol::fake::BlockDeliveryState::ExecutionConfirmed {
            axis_steps, ..
        } = delivery
        {
            self.current_work_steps = axis_steps;
            self.blocks_confirmed_total += count;
            self.controller_state.buffer_depth = Some(0);
        }
        Ok(())
    }

    fn poll_and_verify_status(&mut self) -> Result<(), EngineError> {
        let st_bytes = self
            .controller
            .exchange_control(&V2xxControlCommand::PollStatus.encode())?;
        let st = V2xxStatus50::decode(&st_bytes)?;
        self.apply_status_frame(&st);
        if st.in4_stop_triggered() {
            return Err(EngineError::HardwareStopInputIn4);
        }
        Ok(())
    }

    fn apply_status_frame(&mut self, st: &V2xxStatus50) {
        self.current_work_steps = st.axis_steps;
        self.controller_state.connection = ControllerConnection::ConnectedActive;
        self.controller_state.firmware_version = Some(st.firmware_version.to_string());
        self.controller_state.reported_position_mm = Some(steps_to_mm(st.axis_steps));
        self.controller_state
            .reported_inputs
            .insert(1, st.in1_z_plate_high());
        self.controller_state
            .reported_inputs
            .insert(2, st.in2_x_prox_triggered());
        self.controller_state
            .reported_inputs
            .insert(3, st.in3_y_prox_triggered());
        self.controller_state
            .reported_inputs
            .insert(4, st.in4_stop_triggered());
        self.controller_state
            .reported_outputs
            .insert(1, st.out1_spindle_on());
        self.controller_state
            .reported_outputs
            .insert(4, st.out4_aux_on());
    }

    fn sync_controller_status_from_fake(&mut self) {
        let st = self.controller.snapshot_status();
        self.apply_status_frame(&st);
    }

    fn enter_confirmed_pause(&mut self) -> Result<(), EngineError> {
        self.drain_and_confirm()?;
        let _ = self
            .controller
            .exchange_control(&V2xxControlCommand::SetOutputs { low: 0, high: 0 }.encode());
        self.machine_state.spindle_physically_stopped_known = true;
        self.controller_state.held_confirmed = Some(true);
        self.execution_state.lifecycle = ExecutionLifecycle::PauseConfirmed;
        self.pause_pose_mm = Some(steps_to_mm(self.current_work_steps));
        self.append_journal(JournalRecordKind::PauseConfirmed, true)?;
        let cp = self.build_checkpoint("pause-confirmed");
        self.pause_checkpoint = Some(cp.clone());
        self.append_journal(JournalRecordKind::Checkpoint(Box::new(cp)), true)?;
        self.sync_controller_status_from_fake();
        Ok(())
    }

    fn finish_job(&mut self) -> Result<(), EngineError> {
        self.drain_and_confirm()?;
        let _ = self
            .controller
            .exchange_control(&V2xxControlCommand::SetOutputs { low: 0, high: 0 }.encode());
        self.program_state.spindle_commanded_on = false;
        self.machine_state.spindle_physically_stopped_known = true;
        self.execution_state.lifecycle = ExecutionLifecycle::Completed;
        self.emit_checkpoint("job-completed")?;
        self.append_journal(JournalRecordKind::JobCompleted, true)?;
        self.sync_controller_status_from_fake();
        Ok(())
    }

    fn handle_execution_fault(&mut self, err: &EngineError) -> Result<(), EngineError> {
        let (invalidation, failure_class) = match err {
            EngineError::HardwareStopInputIn4 => (
                TrustInvalidationEvent::EmergencyStop,
                FailureClass::EmergencyStopOrIntervention,
            ),
            EngineError::Protocol(ProtocolError::Disconnected) => (
                TrustInvalidationEvent::UsbDisconnect,
                FailureClass::HostUsbDisconnect,
            ),
            _ => (
                TrustInvalidationEvent::UncontrolledMotion,
                FailureClass::DaemonCrash,
            ),
        };
        apply_invalidation(&mut self.machine_state, invalidation);
        self.last_fault_class = Some(failure_class);
        self.execution_state.lifecycle = ExecutionLifecycle::Faulted;
        self.controller_state.connection = ControllerConnection::Faulted;
        self.append_journal(JournalRecordKind::ControllerLost, true)?;
        self.emit_checkpoint("fault-recorded")?;
        Ok(())
    }

    fn jog_work_to(&mut self, target_work_mm: Point3Mm) -> Result<(), EngineError> {
        let target_mach = self.work_to_machine(target_work_mm);
        check_machine_target_soft_limits(target_mach, &self.machine_state, self.limits)
            .map_err(EngineError::SoftLimit)?;
        let target_steps = mm_to_steps(target_work_mm);
        let delta = [
            target_steps[0] - self.current_work_steps[0],
            target_steps[1] - self.current_work_steps[1],
            target_steps[2] - self.current_work_steps[2],
        ];
        let blocks = encode_linear_steps(
            delta,
            self.profile.capabilities.motion_limits.max_jog_xy.value(),
            V2XX_RAPID_BLOCK_LEN,
            HardwareStopCondition::NONE,
        )?;
        self.stream_blocks(&blocks, V2XX_RAPID_BLOCK_LEN)
    }

    fn work_to_machine(&self, work_mm: Point3Mm) -> Point3Mm {
        Point3Mm {
            x: self.work_origin_machine_mm.x + work_mm.x,
            y: self.work_origin_machine_mm.y + work_mm.y,
            z: work_mm.z,
        }
    }

    fn build_checkpoint(&self, id: &str) -> ExecutionCheckpoint {
        ExecutionCheckpoint {
            checkpoint_id: format!("{id}-{}", self.next_event_idx),
            last_buffered_event: self.execution_state.last_acknowledged_event,
            last_confirmed_event: self.execution_state.last_confirmed_event,
            hardware_steps_xyz: Some(self.current_work_steps),
            program_state: self.program_state.clone(),
            machine_state: self.machine_state.clone(),
            feed_override_pct: self.feed_override_pct,
            elapsed_ms: self.clock_ms,
        }
    }

    fn emit_checkpoint(&mut self, id: &str) -> Result<(), EngineError> {
        let cp = self.build_checkpoint(id);
        self.append_journal(JournalRecordKind::Checkpoint(Box::new(cp)), true)
    }

    fn append_journal(&mut self, kind: JournalRecordKind, sync: bool) -> Result<(), EngineError> {
        if let Some(journal) = &mut self.journal {
            journal.append(self.clock_ms, kind, sync)?;
        }
        Ok(())
    }
}
