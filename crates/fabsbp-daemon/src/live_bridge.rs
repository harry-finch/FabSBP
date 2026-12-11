//! Live `LEVEL 5 — MANUAL MOTION` bridge inside `fabsbp-daemon` (`M12.1` / `R-016`).
//!
//! Translates desktop UI manual motion, `GoToCoordinates`, and separate manual zeroing
//! (`X0`, `Y0`, `Z0`) into safe, soft-limit-checked V2xx commands while strictly blocking
//! outputs (`OUT == 0x00`), motorized homing/probing (`M12.2`), and `.sbp` auto-run (`M13`).

use crate::{DaemonError, DaemonSnapshot};
use fabsbp_core::{
    Axis, ControllerConnection, EventId, ExecutionLifecycle, HardwareAuthorityLevel, MachineState,
    Point3Mm, TrustLevel, ZEstablishmentMethod, ZReferenceSurface,
};
use fabsbp_journal::{
    allocate_unique_journal_path, default_journal_dir, load_journal, plan_recovery, AppendJournal,
    FailureClass, JobIdentity, JournalError, JournalRecordKind, RecoveryPlan, RecoveryStrategy,
};
use fabsbp_profile::{MachineProfile, MeasuredValue};
use fabsbp_protocol::live_constrained_motion::ConstrainedAxis;
use fabsbp_protocol::live_dry_run::{
    LiveDryRunJob, LiveDryRunStep, LiveJobEvent, LiveJobPhase, LEVEL7_SPINDLE_OUTPUT_MASK,
};
use fabsbp_protocol::live_manual::{
    HomeXyConfig, LiveManualV2xxTransport, LiveStopHandle, LiveV2xxManualSession,
    LiveV2xxTelemetry, ManualMoveSegment, ProbeZConfig, MANUAL_MAX_SPEED_XY_MM_S,
    MANUAL_MAX_SPEED_Z_MM_S, MANUAL_START_SPEED_MM_S, V2XX_MIN_ENCODABLE_SPEED_MM_S,
};
use fabsbp_protocol::live_spindle::{read_and_verify_spindle_rpm, set_and_verify_spindle_rpm};
use fabsbp_protocol::motion_planner::{
    validate_contour_config, AxisDynamics, ContourConfig, RampProfile,
};
use fabsbp_protocol::stepgen::{steps_to_mm, STEPS_PER_MM_XY, STEPS_PER_MM_Z};
use fabsbp_protocol::v2xx::output_bits;
use fabsbp_protocol::ControllerTransport;
use fabsbp_sbp::{
    compute_runtime_eta, ExecutionEventKind, ExecutionPlan, JobTimeline, SpindleIntent,
};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{mpsc, Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{SystemTime, UNIX_EPOCH};

fn now_epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

struct ActiveRunJournal {
    journal: AppendJournal,
    plan_event_ids: Vec<EventId>,
    last_recorded_completed_count: usize,
}

/// Durable per-run `fabsbp-journal` registry fed directly by V2xx worker events (`INT-AUDIT-02.1`, `AUD-104`).
///
/// Keeps an independent open writer per `run_id` until its own terminal event (`Completed` /
/// `Aborted` / `Faulted`) is durably flushed — so opening job B before job A's background
/// writer finishes draining NEVER discards A's closing record!
pub(crate) struct LiveJournalState {
    journals_dir: PathBuf,
    runs: BTreeMap<u64, ActiveRunJournal>,
    latest_run_id: Option<u64>,
    last_journal_path: Option<PathBuf>,
    last_journal_error: Option<String>,
    #[cfg(test)]
    pub(crate) fail_next_append: bool,
}

impl LiveJournalState {
    pub(crate) fn new(journals_dir: PathBuf) -> Self {
        Self {
            journals_dir,
            runs: BTreeMap::new(),
            latest_run_id: None,
            last_journal_path: None,
            last_journal_error: None,
            #[cfg(test)]
            fail_next_append: false,
        }
    }

    #[cfg(test)]
    pub(crate) fn start_job(
        &mut self,
        run_id: u64,
        plan: &ExecutionPlan,
        profile: &MachineProfile,
        authority: HardwareAuthorityLevel,
    ) -> Result<PathBuf, DaemonError> {
        self.start_job_with_contour(run_id, plan, profile, authority, ContourConfig::default())
    }

    pub(crate) fn start_job_with_contour(
        &mut self,
        run_id: u64,
        plan: &ExecutionPlan,
        profile: &MachineProfile,
        authority: HardwareAuthorityLevel,
        contour_config: ContourConfig,
    ) -> Result<PathBuf, DaemonError> {
        self.start_job_with_contour_and_checkpoint(
            run_id,
            plan,
            profile,
            authority,
            contour_config,
            None,
            0,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn start_job_with_contour_and_checkpoint(
        &mut self,
        run_id: u64,
        plan: &ExecutionPlan,
        profile: &MachineProfile,
        authority: HardwareAuthorityLevel,
        contour_config: ContourConfig,
        inherited_confirmed_event: Option<EventId>,
        initial_confirmed_count: usize,
    ) -> Result<PathBuf, DaemonError> {
        let path = allocate_unique_journal_path(&self.journals_dir, "live-m13");
        let identity = JobIdentity {
            job_id: plan.source_file.clone(),
            source_sha256: plan.source_sha256.clone(),
            plan_sha256: plan.plan_sha256.clone(),
            compiler_version: plan.compiler_version.clone(),
            profile_id: profile.id.clone(),
            profile_revision: profile.revision,
            profile_sha256: Some(fabsbp_profile::profile_sha256(profile)),
            contour_mode: Some(contour_config.mode.journal_tag()),
            contour_tolerance_um: contour_config.mode.tolerance_um(),
            arc_chord_tolerance_um: contour_config.chord_tolerance_um(),
            authority_at_start: authority,
        };
        let mut journal = AppendJournal::create_exclusive(&path, &identity, now_epoch_ms())
            .map_err(|e| DaemonError::Ipc(format!("création du journal durable refusée : {e}")))?;
        if let Some(ev_id) = inherited_confirmed_event {
            journal
                .append(
                    now_epoch_ms(),
                    JournalRecordKind::EventConfirmed(ev_id),
                    true,
                )
                .map_err(|e| {
                    DaemonError::Ipc(format!(
                        "écriture point de reprise initial dans le journal refusée : {e}"
                    ))
                })?;
        }
        self.runs.insert(
            run_id,
            ActiveRunJournal {
                journal,
                plan_event_ids: plan.events.iter().map(|ev| ev.id).collect(),
                last_recorded_completed_count: initial_confirmed_count,
            },
        );
        self.latest_run_id = Some(run_id);
        self.last_journal_path = Some(path.clone());
        self.last_journal_error = None;
        Ok(path)
    }

    fn append_to_run(&mut self, run_id: u64, kind: JournalRecordKind, sync_data: bool) -> bool {
        #[cfg(test)]
        if self.fail_next_append {
            self.fail_next_append = false;
            self.last_journal_error =
                Some("erreur écriture journal durable : panne I/O injectée".to_owned());
            return false;
        }
        let Some(run) = self.runs.get_mut(&run_id) else {
            return false;
        };
        match run.journal.append(now_epoch_ms(), kind, sync_data) {
            Ok(_) => true,
            Err(err) => {
                self.last_journal_error = Some(format!("erreur écriture journal durable : {err}"));
                false
            }
        }
    }

    /// Appends one operator-originated record to the latest active run; returns `true` strictly on write success.
    pub(crate) fn record(&mut self, kind: JournalRecordKind, sync_data: bool) -> bool {
        let Some(run_id) = self.latest_run_id else {
            return false;
        };
        self.append_to_run(run_id, kind, sync_data)
    }

    /// Closes and removes a specific `run_id` journal (e.g. if launching on the worker failed).
    pub(crate) fn abort_and_close_run(&mut self, run_id: u64) {
        let _ = self.append_to_run(run_id, JournalRecordKind::Aborted, true);
        self.runs.remove(&run_id);
        if self.latest_run_id == Some(run_id) {
            self.latest_run_id = self.runs.keys().next_back().copied();
        }
    }

    /// Applies one worker-emitted lifecycle/physical confirmation event strictly scoped to `run_id`.
    ///
    /// Because every run keeps its own open writer in `self.runs` until its terminal event is
    /// processed (`AUD-104`), a newly started job B never drops A's pending `Completed` flush,
    /// AND A's terminal event can never close or corrupt B!
    #[allow(clippy::too_many_lines)]
    pub(crate) fn apply_worker_event(&mut self, event: &LiveJobEvent) {
        let ev_run_id = match event {
            LiveJobEvent::Started { run_id }
            | LiveJobEvent::EventConfirmed { run_id, .. }
            | LiveJobEvent::RecoveryReentryStepCompleted { run_id, .. }
            | LiveJobEvent::PauseConfirmed { run_id }
            | LiveJobEvent::ManualJogDuringPause { run_id, .. }
            | LiveJobEvent::ReentryPrepared { run_id }
            | LiveJobEvent::Resumed { run_id }
            | LiveJobEvent::Completed { run_id, .. }
            | LiveJobEvent::Aborted { run_id, .. }
            | LiveJobEvent::ControllerLost { run_id, .. }
            | LiveJobEvent::Faulted { run_id, .. } => *run_id,
        };
        if !self.runs.contains_key(&ev_run_id) {
            return;
        }
        match event {
            LiveJobEvent::Started { .. } => {}
            LiveJobEvent::EventConfirmed {
                completed_count, ..
            } => {
                let Some((start_idx, target, ids)) = self.runs.get(&ev_run_id).map(|r| {
                    let target = (*completed_count).min(r.plan_event_ids.len());
                    let ids = if r.last_recorded_completed_count < target {
                        r.plan_event_ids[r.last_recorded_completed_count..target].to_vec()
                    } else {
                        Vec::new()
                    };
                    (r.last_recorded_completed_count, target, ids)
                }) else {
                    return;
                };
                for (offset, ev_id) in ids.into_iter().enumerate() {
                    let is_batch_end = start_idx + offset + 1 == target;
                    if !self.append_to_run(
                        ev_run_id,
                        JournalRecordKind::EventConfirmed(ev_id),
                        is_batch_end,
                    ) {
                        break;
                    }
                    if let Some(run) = self.runs.get_mut(&ev_run_id) {
                        run.last_recorded_completed_count += 1;
                    }
                }
            }
            LiveJobEvent::RecoveryReentryStepCompleted { stage, .. } => {
                // Preparatory recovery re-entry moves NEVER advance `EventConfirmed` (`AUD-005`).
                let _ = self.append_to_run(
                    ev_run_id,
                    JournalRecordKind::WorkflowStepExecuted {
                        sequence: "recovery_reentry".to_owned(),
                        step_index: 0,
                        action: stage.clone(),
                        detail: "étape préparatoire reprise (curseur SBP inchangé)".to_owned(),
                    },
                    true,
                );
            }
            LiveJobEvent::PauseConfirmed { .. } => {
                let _ = self.append_to_run(ev_run_id, JournalRecordKind::PauseConfirmed, true);
            }
            LiveJobEvent::ManualJogDuringPause { .. } => {
                let _ = self.append_to_run(
                    ev_run_id,
                    JournalRecordKind::ManualInterventionDuringPause,
                    true,
                );
            }
            LiveJobEvent::ReentryPrepared { .. } => {
                let _ = self.append_to_run(
                    ev_run_id,
                    JournalRecordKind::WorkflowStepExecuted {
                        sequence: "pause_reentry".to_owned(),
                        step_index: 0,
                        action: "reentry_prepared".to_owned(),
                        detail: "SafeZ -> XY de pause vérifié par ST50".to_owned(),
                    },
                    true,
                );
            }
            LiveJobEvent::Resumed { .. } => {
                let _ = self.append_to_run(ev_run_id, JournalRecordKind::Resumed, true);
            }
            LiveJobEvent::Completed { total_events, .. } => {
                let ids = self
                    .runs
                    .get(&ev_run_id)
                    .map(|r| {
                        let target = (*total_events).min(r.plan_event_ids.len());
                        if r.last_recorded_completed_count < target {
                            r.plan_event_ids[r.last_recorded_completed_count..target].to_vec()
                        } else {
                            Vec::new()
                        }
                    })
                    .unwrap_or_default();
                let mut all_ok = true;
                for ev_id in ids {
                    if !self.append_to_run(
                        ev_run_id,
                        JournalRecordKind::EventConfirmed(ev_id),
                        false,
                    ) {
                        all_ok = false;
                        break;
                    }
                    if let Some(run) = self.runs.get_mut(&ev_run_id) {
                        run.last_recorded_completed_count += 1;
                    }
                }
                if all_ok {
                    let _ = self.append_to_run(ev_run_id, JournalRecordKind::JobCompleted, true);
                }
                self.runs.remove(&ev_run_id);
                if self.latest_run_id == Some(ev_run_id) {
                    self.latest_run_id = self.runs.keys().next_back().copied();
                }
            }
            LiveJobEvent::Aborted { .. } => {
                let _ = self.append_to_run(ev_run_id, JournalRecordKind::Aborted, true);
                self.runs.remove(&ev_run_id);
                if self.latest_run_id == Some(ev_run_id) {
                    self.latest_run_id = self.runs.keys().next_back().copied();
                }
            }
            LiveJobEvent::ControllerLost { .. } | LiveJobEvent::Faulted { .. } => {
                let _ = self.append_to_run(ev_run_id, JournalRecordKind::ControllerLost, true);
                self.runs.remove(&ev_run_id);
                if self.latest_run_id == Some(ev_run_id) {
                    self.latest_run_id = self.runs.keys().next_back().copied();
                }
            }
        }
    }

    #[cfg(test)]
    pub(crate) fn last_path(&self) -> Option<&PathBuf> {
        self.last_journal_path.as_ref()
    }

    #[cfg(test)]
    pub(crate) fn last_error(&self) -> Option<&str> {
        self.last_journal_error.as_deref()
    }

    #[cfg(test)]
    pub(crate) fn recorded_completed_count(&self) -> usize {
        self.latest_run_id
            .and_then(|id| self.runs.get(&id))
            .map_or(0, |r| r.last_recorded_completed_count)
    }

    #[cfg(test)]
    pub(crate) fn active_run_id(&self) -> Option<u64> {
        self.latest_run_id
    }
}

/// Spawns the dedicated background journal consumer thread decoupling disk durability
/// from both UI polling and the time-critical USB motion loop (`INT-AUDIT-02.1`).
pub(crate) fn spawn_live_journal_writer(
    journal: Arc<Mutex<LiveJournalState>>,
    rx: mpsc::Receiver<LiveJobEvent>,
) -> Result<JoinHandle<()>, DaemonError> {
    std::thread::Builder::new()
        .name("fabsbp-journal-writer".to_owned())
        .spawn(move || {
            while let Ok(ev) = rx.recv() {
                if let Ok(mut guard) = journal.lock() {
                    guard.apply_worker_event(&ev);
                }
            }
        })
        .map_err(|e| DaemonError::Ipc(format!("lancement thread journal durable impossible : {e}")))
}

/// Pure, unified Z-reference resolution pairing `machine_state` with a probe `op_id` (`INT-AUDIT-02.2`).
///
/// Guarantees that a previously completed Z probe can NEVER resurrect `Trusted` Z state after
/// a failed manual Z0 write or a rejected/newly-started Z probe.
#[must_use]
pub fn resolve_live_z_state(
    machine_state: &MachineState,
    pending_z_probe: Option<(u64, ZReferenceSurface)>,
    tel_z_probe_completed: bool,
    tel_z_probe_completed_op_id: Option<u64>,
) -> (
    TrustLevel,
    Option<ZReferenceSurface>,
    Option<ZEstablishmentMethod>,
    bool,
) {
    if tel_z_probe_completed {
        if let (Some((pending_id, surface)), Some(done_id)) =
            (pending_z_probe, tel_z_probe_completed_op_id)
        {
            if pending_id == done_id {
                return (
                    TrustLevel::Trusted,
                    Some(surface),
                    Some(ZEstablishmentMethod::MotorizedZPlate),
                    true,
                );
            }
        }
    }
    (
        machine_state.z_reference_trust.clone(),
        machine_state.z_reference_surface,
        machine_state.z_establishment_method,
        false,
    )
}

/// Active live V2xx controller state owned by `MachineDaemon` (`LEVEL 5` / `LEVEL 6` dry-run).
pub struct LiveManualBridge {
    session: LiveV2xxManualSession,
    work_origin_machine_mm: Point3Mm,
    machine_state: MachineState,
    /// `(probe_op_id, declared_surface)` set ONLY after `start_probe_z` admission succeeds.
    pending_z_probe: Option<(u64, ZReferenceSurface)>,
    dry_run_unlocked: bool,
    /// Explicitly `false` by default (`OUT == 0x00`); unlocked ONLY for supervised `M15` (`LEVEL 7`).
    spindle_outputs_unlocked: bool,
    journal: Arc<Mutex<LiveJournalState>>,
    journal_event_tx: Option<mpsc::Sender<LiveJobEvent>>,
    journal_writer: Option<JoinHandle<()>>,
    default_jog_speed_xy_mm_s: f64,
    default_jog_speed_z_mm_s: f64,
}

impl Drop for LiveManualBridge {
    fn drop(&mut self) {
        // Close channel so the background journal writer finishes draining pending events and exits.
        self.journal_event_tx = None;
        if let Some(handle) = self.journal_writer.take() {
            let _ = handle.join();
        }
    }
}

impl LiveManualBridge {
    /// Connects to the real ShopBot V2xx controller at `LEVEL 5 — MANUAL MOTION`.
    pub fn connect() -> Result<Self, DaemonError> {
        let session = LiveV2xxManualSession::connect(HardwareAuthorityLevel::Level5ManualMotion)
            .map_err(|e| DaemonError::Ipc(e.to_string()))?;
        Self::from_session(session, default_journal_dir())
    }

    /// Wraps an already-established [`LiveV2xxManualSession`] (used for end-to-end daemon+worker
    /// integration tests against a fake wire transport without USB hardware).
    pub fn from_session(
        session: LiveV2xxManualSession,
        journals_dir: PathBuf,
    ) -> Result<Self, DaemonError> {
        let journal = Arc::new(Mutex::new(LiveJournalState::new(journals_dir)));
        let (tx, rx) = mpsc::channel();
        let writer = spawn_live_journal_writer(Arc::clone(&journal), rx)?;
        Ok(Self {
            session,
            work_origin_machine_mm: Point3Mm::default(),
            machine_state: MachineState::default(),
            pending_z_probe: None,
            dry_run_unlocked: false,
            spindle_outputs_unlocked: false,
            journal,
            journal_event_tx: Some(tx),
            journal_writer: Some(writer),
            default_jog_speed_xy_mm_s: 35.0,
            default_jog_speed_z_mm_s: 20.0,
        })
    }

    /// Returns a snapshot of the underlying live V2xx telemetry.
    #[must_use]
    pub fn telemetry(&self) -> LiveV2xxTelemetry {
        self.session.telemetry()
    }

    /// Cleanly stops the underlying V2xx worker, joins it, and returns its final telemetry
    /// (preserving `OutputsDisarmState::UnconfirmedUnknown` if disarm failed on disconnect, `Point 4`).
    pub fn shutdown_and_telemetry(&mut self) -> LiveV2xxTelemetry {
        self.session.shutdown()
    }

    /// Returns active live authority (`Level5` by default, `Level6` dry-run, `Level7` spindle/outputs).
    #[must_use]
    pub const fn authority(&self) -> HardwareAuthorityLevel {
        if self.spindle_outputs_unlocked {
            HardwareAuthorityLevel::Level7SpindleOutputControl
        } else if self.dry_run_unlocked {
            HardwareAuthorityLevel::Level6AutomatedNonCuttingJob
        } else {
            HardwareAuthorityLevel::Level5ManualMotion
        }
    }

    /// Explicitly unlocks or re-locks `LEVEL 6 — DRY-RUN AUTOMATIC EXECUTION` (`OUT == 0x00`).
    ///
    /// If downgrading from `LEVEL 7`, immediately revokes future output activations AND verifies
    /// `0xF0 00 00` readback before reporting clean disarm (`AUD-003`).
    pub fn set_dry_run_unlocked(&mut self, unlocked: bool) -> Result<(), DaemonError> {
        let mut disarm_err: Option<String> = None;
        if !unlocked && self.spindle_outputs_unlocked {
            self.spindle_outputs_unlocked = false;
            self.session.set_spindle_outputs_allowed(false);
            if self.has_active_job() {
                self.session.stop_motion();
            }
            if let Err(err) = self.session.clear_all_outputs() {
                disarm_err = Some(err.to_string());
            }
        }
        self.dry_run_unlocked = unlocked;
        let detail = match &disarm_err {
            Some(err) => {
                format!("LEVEL 7 reverrouillé — ALERTE coupure sorties non confirmée : {err}")
            }
            None => "OUT verrouillé à 0x00 (confirmé)".to_owned(),
        };
        self.record_journal(
            JournalRecordKind::WorkflowStepExecuted {
                sequence: "level6_authority".to_owned(),
                step_index: 0,
                action: if unlocked {
                    "level6_dry_run_unlocked".to_owned()
                } else {
                    "level6_dry_run_locked".to_owned()
                },
                detail,
            },
            true,
        );
        if let Some(err) = disarm_err {
            return Err(DaemonError::Ipc(format!(
                "retour LEVEL 5 effectué (nouvelles activations interdites), MAIS coupure sorties NON CONFIRMÉE : {err}"
            )));
        }
        Ok(())
    }

    /// Explicitly unlocks or re-locks `LEVEL 7 — SPINDLE & OUTPUTS` (`M15` / `R-019`).
    ///
    /// - Unlocking requires `qualification_confirmed == true`, idle machine, connected controller,
    ///   and `IN4` Stop released (`AUD-003`).
    /// - Re-locking immediately revokes all future output activations (`spindle_outputs_allowed = false`)
    ///   and verifies `0xF0 00 00` confirmation in `ST50[49]`, surfacing an explicit error if
    ///   readback fails or times out (`AUD-003`).
    pub fn set_spindle_outputs_unlocked(
        &mut self,
        unlocked: bool,
        qualification_confirmed: bool,
    ) -> Result<(), DaemonError> {
        if unlocked {
            if !qualification_confirmed {
                return Err(DaemonError::Ipc(
                    "déverrouillage LEVEL 7 refusé : confirmation explicite de session de qualification M15 requise"
                        .to_owned(),
                ));
            }
            if self.has_active_job() {
                return Err(DaemonError::Ipc(
                    "déverrouillage LEVEL 7 refusé pendant qu'un job est actif ou en pause"
                        .to_owned(),
                ));
            }
            let tel = self.session.telemetry();
            if !tel.connected {
                return Err(DaemonError::Ipc(
                    "déverrouillage LEVEL 7 refusé : contrôleur ShopBot V2xx déconnecté".to_owned(),
                ));
            }
            if tel.in4_stop {
                return Err(DaemonError::Ipc(
                    "déverrouillage LEVEL 7 refusé : bouton Stop (IN4) actif".to_owned(),
                ));
            }
            self.dry_run_unlocked = true;
            self.spindle_outputs_unlocked = true;
            self.session.set_spindle_outputs_allowed(true);
            self.record_journal(
                JournalRecordKind::WorkflowStepExecuted {
                    sequence: "level7_authority".to_owned(),
                    step_index: 0,
                    action: "level7_spindle_unlocked".to_owned(),
                    detail: "LEVEL 7 broche & sorties débloqué sous supervision qualifiée (M15)"
                        .to_owned(),
                },
                true,
            );
            return Ok(());
        }

        // Re-lock: revoke permission FIRST and interrupt any active job so no queued activation
        // or in-progress spindle program can continue (`AUD-003`, `Point 3`).
        self.spindle_outputs_unlocked = false;
        self.session.set_spindle_outputs_allowed(false);
        if self.has_active_job() {
            self.session.stop_motion();
        }
        match self.session.clear_all_outputs() {
            Ok(()) => {
                self.record_journal(
                    JournalRecordKind::WorkflowStepExecuted {
                        sequence: "level7_authority".to_owned(),
                        step_index: 0,
                        action: "level7_spindle_locked".to_owned(),
                        detail: "LEVEL 7 reverrouillé — coupure OUT=0x00 confirmée par ST50"
                            .to_owned(),
                    },
                    true,
                );
                Ok(())
            }
            Err(err) => {
                self.record_journal(
                    JournalRecordKind::WorkflowStepExecuted {
                        sequence: "level7_authority".to_owned(),
                        step_index: 0,
                        action: "level7_spindle_lock_unconfirmed".to_owned(),
                        detail: format!(
                            "LEVEL 7 reverrouillé (activations interdites) — COUPURE SORTIES NON CONFIRMÉE : {err}"
                        ),
                    },
                    true,
                );
                Err(DaemonError::Ipc(format!(
                    "LEVEL 7 verrouillé (nouvelles activations interdites), MAIS coupure sorties NON CONFIRMÉE : {err}"
                )))
            }
        }
    }

    /// Turns the real HSD spindle ON (`OUT1 | OUT4` after `COM7` RPM verification) or OFF (`AUD-002`).
    pub fn set_live_spindle(
        &mut self,
        active: bool,
        target_rpm: Option<u16>,
        profile: &MachineProfile,
    ) -> Result<(), DaemonError> {
        let tel = self.session.telemetry();
        let spindle_mask = output_bits::OUT1_SPINDLE | output_bits::OUT4_AUX;
        if !active {
            // Immediate spindle shutdown clears ONLY spindle bits without activating any bit (`AUD-002`).
            let next_low = self
                .session
                .clear_output_bits(spindle_mask, 0)
                .map_err(|e| DaemonError::Ipc(e.to_string()))?;
            self.record_journal(
                JournalRecordKind::WorkflowStepExecuted {
                    sequence: "m15_spindle".to_owned(),
                    step_index: 0,
                    action: "spindle_manual_off".to_owned(),
                    detail: format!("OUT_lo=0x{next_low:02X}"),
                },
                true,
            );
            return Ok(());
        }
        if !self.spindle_outputs_unlocked {
            return Err(DaemonError::Ipc(
                "broche verrouillée en LEVEL 5/6 — déverrouillez explicitement LEVEL 7 (M15) après validation M14"
                    .to_owned(),
            ));
        }
        if tel.in4_stop {
            return Err(DaemonError::Ipc(
                "bouton Stop (IN4) actif — mise en marche broche refusée".to_owned(),
            ));
        }
        if self.has_active_job() {
            return Err(DaemonError::Ipc(
                "commande manuelle broche refusée pendant un job actif".to_owned(),
            ));
        }
        let min_rpm = u16::try_from(profile.capabilities.spindle.min_rpm.value()).unwrap_or(6_000);
        let max_rpm = u16::try_from(profile.capabilities.spindle.max_rpm.value()).unwrap_or(18_000);
        // Capture `stop_epoch` BEFORE blocking on `COM7` so any Stop received during Modbus I/O
        // cancels `OUT1|OUT4` before it can ever be written (`Action 1`).
        let stop_epoch = self.session.stop_epoch();
        let confirmed_rpm = if let Some(rpm) = target_rpm {
            set_and_verify_spindle_rpm(self.authority(), rpm, min_rpm, max_rpm)
                .map_err(|e| DaemonError::Ipc(e.to_string()))?
        } else {
            read_and_verify_spindle_rpm(self.authority(), min_rpm, max_rpm)
                .map_err(|e| DaemonError::Ipc(e.to_string()))?
        };
        if self.session.stop_epoch() != stop_epoch {
            return Err(DaemonError::Ipc(
                "démarrage broche annulé : Stop reçu pendant la vérification COM7".to_owned(),
            ));
        }
        self.session.set_confirmed_spindle_rpm(Some(confirmed_rpm));
        // Atomically set ONLY `spindle_mask` on top of fresh live `ST50[49]` (`Actions 1 & 3`).
        let next_low = self
            .session
            .set_output_bits(self.authority(), spindle_mask, 0, Some(stop_epoch))
            .map_err(|e| DaemonError::Ipc(e.to_string()))?;
        self.record_journal(
            JournalRecordKind::WorkflowStepExecuted {
                sequence: "m15_spindle".to_owned(),
                step_index: 0,
                action: "spindle_manual_on".to_owned(),
                detail: format!("COM7 confirmé {confirmed_rpm} tr/min, OUT_lo=0x{next_low:02X}"),
            },
            true,
        );
        Ok(())
    }

    /// Updates the live spindle RPM on `COM7` (with mandatory `0x0023` readback, `M15` / `LEVEL 7`).
    pub fn set_live_spindle_rpm(
        &mut self,
        rpm: u16,
        profile: &MachineProfile,
    ) -> Result<(), DaemonError> {
        if !self.spindle_outputs_unlocked {
            return Err(DaemonError::Ipc(
                "réglage RPM verrouillé en LEVEL 5/6 — déverrouillez LEVEL 7 (M15)".to_owned(),
            ));
        }
        let min_rpm = u16::try_from(profile.capabilities.spindle.min_rpm.value()).unwrap_or(6_000);
        let max_rpm = u16::try_from(profile.capabilities.spindle.max_rpm.value()).unwrap_or(18_000);
        let confirmed = set_and_verify_spindle_rpm(self.authority(), rpm, min_rpm, max_rpm)
            .map_err(|e| DaemonError::Ipc(e.to_string()))?;
        self.session.set_confirmed_spindle_rpm(Some(confirmed));
        Ok(())
    }

    /// Toggles the workshop dust-extraction relay output (`OUT5`–`OUT8`, `M15` / `LEVEL 7`).
    ///
    /// Strictly refuses activation if `LEVEL 7` is locked, if `wired == false`, or if `output_pin`
    /// is still a `placeholder` (a TOML line never equals hardware qualification).
    pub fn set_live_dust(
        &mut self,
        active: bool,
        profile: &MachineProfile,
    ) -> Result<(), DaemonError> {
        let dust = &profile.workshop.dust_extraction;
        let pin = dust.output_pin.as_ref().map_or(5, MeasuredValue::value);
        let bit_mask: u8 = if (5..=8).contains(&pin) {
            1_u8 << (pin - 1)
        } else {
            return Err(DaemonError::Ipc(format!(
                "sortie aspiration OUT{pin} hors plage basse qualifiable (OUT5..OUT8)"
            )));
        };
        let tel = self.session.telemetry();
        if !active {
            let _ = self
                .session
                .clear_output_bits(bit_mask, 0)
                .map_err(|e| DaemonError::Ipc(e.to_string()))?;
            return Ok(());
        }
        if !self.spindle_outputs_unlocked {
            return Err(DaemonError::Ipc(
                "commande de sortie numérique (0xF0 / aspiration) interdite en LEVEL 5/6 (OUT == 0x00 exigé)"
                    .to_owned(),
            ));
        }
        if !dust.wired || !matches!(dust.output_pin, Some(MeasuredValue::Confirmed { .. })) {
            return Err(DaemonError::Ipc(format!(
                "aspiration OUT{pin} non qualifiée dans le profil (status != confirmed ou non câblée)"
            )));
        }
        if tel.in4_stop {
            return Err(DaemonError::Ipc(
                "bouton Stop (IN4) actif — activation aspiration refusée".to_owned(),
            ));
        }
        // Strictly set ONLY the dust relay bit against fresh live `ST50[49]` (`Action 3`) so a
        // dust request can NEVER copy or revive a previous spindle bit, and automatically cancels
        // on timeout or Stop (`Actions 1-2`).
        let stop_epoch = self.session.stop_epoch();
        let _ = self
            .session
            .set_output_bits(self.authority(), bit_mask, 0, Some(stop_epoch))
            .map_err(|e| DaemonError::Ipc(e.to_string()))?;
        Ok(())
    }

    fn record_journal(&self, kind: JournalRecordKind, sync_data: bool) {
        if let Ok(mut guard) = self.journal.lock() {
            let _ = guard.record(kind, sync_data);
        }
    }

    /// Returns a lock-free stop handle that can fire `Stop` immediately without acquiring the daemon mutex.
    #[must_use]
    pub fn stop_handle(&self) -> LiveStopHandle {
        self.session.stop_handle()
    }

    /// Immediately triggers a lock-free controlled deceleration stop (`0x78`).
    pub fn stop_motion(&self) {
        self.session.stop_motion();
    }

    /// Returns `true` when the real controller has any active/admitted manual or job operation.
    #[must_use]
    pub fn is_moving(&self) -> bool {
        self.session.has_active_operation()
    }

    /// Returns `true` when the daemon MUST NOT shut down (any job admitted/running/paused or live op).
    #[must_use]
    pub fn is_busy_for_shutdown(&self) -> bool {
        self.has_active_job() || self.session.has_active_operation()
    }

    /// Executes a bounded incremental jog on the real ShopBot V2xx (`OUT == 0x00`).
    #[allow(clippy::cast_possible_truncation)]
    pub fn manual_jog(
        &self,
        delta_mm: Point3Mm,
        speed_mm_s: Option<f64>,
        profile: &MachineProfile,
    ) -> Result<(), DaemonError> {
        if !delta_mm.x.is_finite() || !delta_mm.y.is_finite() || !delta_mm.z.is_finite() {
            return Err(DaemonError::Ipc("déplacement jog non fini".to_owned()));
        }

        let tel = self.session.telemetry();
        let target_machine = Point3Mm {
            x: tel.position_mm.x + delta_mm.x,
            y: tel.position_mm.y + delta_mm.y,
            z: tel.position_mm.z + delta_mm.z,
        };
        self.check_soft_limits(target_machine, delta_mm, profile)?;

        let delta_steps = [
            (delta_mm.x * STEPS_PER_MM_XY).round() as i32,
            (delta_mm.y * STEPS_PER_MM_XY).round() as i32,
            (delta_mm.z * STEPS_PER_MM_Z).round() as i32,
        ];
        if delta_steps == [0, 0, 0] {
            return Ok(());
        }

        let has_z = delta_steps[2] != 0;
        let profile_max_xy = (profile.capabilities.motion_limits.max_jog_xy.value() / 60.0)
            .min(MANUAL_MAX_SPEED_XY_MM_S);
        let profile_max_z = (profile.capabilities.motion_limits.max_jog_z.value() / 60.0)
            .min(MANUAL_MAX_SPEED_Z_MM_S);

        let cruise = if has_z {
            checked_profile_speed(
                speed_mm_s.unwrap_or(self.default_jog_speed_z_mm_s),
                MANUAL_START_SPEED_MM_S,
                profile_max_z,
                "jog Z",
            )?
        } else {
            checked_profile_speed(
                speed_mm_s.unwrap_or(self.default_jog_speed_xy_mm_s),
                MANUAL_START_SPEED_MM_S,
                profile_max_xy,
                "jog XY",
            )?
        };

        if tel.job_phase == LiveJobPhase::Paused {
            return self
                .session
                .enqueue_pause_manual_jog(delta_steps, cruise)
                .map_err(|e| DaemonError::Ipc(e.to_string()));
        }

        self.session
            .enqueue_move_segments(vec![ManualMoveSegment {
                delta_steps,
                cruise_speed_mm_s: cruise,
            }])
            .map_err(|e| DaemonError::Ipc(e.to_string()))
    }

    /// Single source of truth for the active work origin (`machine - work`) used identically
    /// by `overlay_snapshot` AND `go_to_work` so displayed and commanded positions never diverge.
    fn effective_work_origin(
        &self,
        tel: &fabsbp_protocol::live_manual::LiveV2xxTelemetry,
    ) -> Point3Mm {
        let (_, _, _, probe_active) = resolve_live_z_state(
            &self.machine_state,
            self.pending_z_probe,
            tel.z_probe_completed,
            tel.z_probe_completed_op_id,
        );
        let origin_z = if probe_active {
            0.0
        } else {
            self.work_origin_machine_mm.z
        };
        Point3Mm {
            x: self.work_origin_machine_mm.x,
            y: self.work_origin_machine_mm.y,
            z: origin_z,
        }
    }

    /// Moves the real ShopBot to target work coordinates (`safe_z_first` supported, soft-limit checked).
    #[allow(clippy::cast_possible_truncation, clippy::similar_names)]
    pub fn go_to_work(
        &self,
        work_x_mm: f64,
        work_y_mm: f64,
        work_z_mm: f64,
        safe_z_first: bool,
        speed_mm_s: Option<f64>,
        profile: &MachineProfile,
    ) -> Result<(), DaemonError> {
        if !work_x_mm.is_finite() || !work_y_mm.is_finite() || !work_z_mm.is_finite() {
            return Err(DaemonError::Ipc("coordonnées GoTo invalides".to_owned()));
        }
        let tel = self.session.telemetry();
        let origin = self.effective_work_origin(&tel);
        let target_machine = Point3Mm {
            x: work_x_mm + origin.x,
            y: work_y_mm + origin.y,
            z: work_z_mm + origin.z,
        };
        let total_delta = Point3Mm {
            x: target_machine.x - tel.position_mm.x,
            y: target_machine.y - tel.position_mm.y,
            z: target_machine.z - tel.position_mm.z,
        };
        self.check_soft_limits(target_machine, total_delta, profile)?;

        let profile_max_xy = (profile.capabilities.motion_limits.max_jog_xy.value() / 60.0)
            .min(MANUAL_MAX_SPEED_XY_MM_S);
        let profile_max_z = (profile.capabilities.motion_limits.max_jog_z.value() / 60.0)
            .min(MANUAL_MAX_SPEED_Z_MM_S);
        let xy_speed = checked_profile_speed(
            speed_mm_s.unwrap_or(self.default_jog_speed_xy_mm_s),
            MANUAL_START_SPEED_MM_S,
            profile_max_xy,
            "GoTo XY",
        )?;
        let z_speed = checked_profile_speed(
            speed_mm_s.unwrap_or(self.default_jog_speed_z_mm_s),
            MANUAL_START_SPEED_MM_S,
            profile_max_z,
            "GoTo Z",
        )?;

        let target_steps = [
            (target_machine.x * STEPS_PER_MM_XY).round() as i32,
            (target_machine.y * STEPS_PER_MM_XY).round() as i32,
            (target_machine.z * STEPS_PER_MM_Z).round() as i32,
        ];
        let cur_steps = tel.axis_steps;
        let dx = target_steps[0] - cur_steps[0];
        let dy = target_steps[1] - cur_steps[1];
        let mut segments = Vec::new();

        // Only climb to SafeZ first when XY actually moves (`dx != 0 || dy != 0`);
        // a pure Z-only GoTo moves directly to the target Z height.
        if safe_z_first && (dx != 0 || dy != 0) {
            // Retract Z cleanly to max(current_z, target_z, work_z=25 mm) before XY traverse.
            let desired_safe_z = tel
                .position_mm
                .z
                .max(target_machine.z)
                .max(origin.z + 25.0)
                .min(profile.capabilities.envelope_mm.z_travel_mm.value());
            let safe_z_steps = (desired_safe_z * STEPS_PER_MM_Z).round() as i32;
            let dz_up = safe_z_steps - cur_steps[2];
            if dz_up > 0 {
                segments.push(ManualMoveSegment {
                    delta_steps: [0, 0, dz_up],
                    cruise_speed_mm_s: z_speed,
                });
            }
            segments.push(ManualMoveSegment {
                delta_steps: [dx, dy, 0],
                cruise_speed_mm_s: xy_speed,
            });
            let z_after_retract = cur_steps[2] + dz_up.max(0);
            let dz_final = target_steps[2] - z_after_retract;
            if dz_final != 0 {
                segments.push(ManualMoveSegment {
                    delta_steps: [0, 0, dz_final],
                    cruise_speed_mm_s: z_speed,
                });
            }
        } else {
            let dz = target_steps[2] - cur_steps[2];
            if dx != 0 || dy != 0 {
                segments.push(ManualMoveSegment {
                    delta_steps: [dx, dy, 0],
                    cruise_speed_mm_s: xy_speed,
                });
            }
            if dz != 0 {
                segments.push(ManualMoveSegment {
                    delta_steps: [0, 0, dz],
                    cruise_speed_mm_s: z_speed,
                });
            }
        }

        if segments.is_empty() {
            return Ok(());
        }
        self.session
            .enqueue_move_segments(segments)
            .map_err(|e| DaemonError::Ipc(e.to_string()))
    }

    /// Starts smooth hold-to-move continuous jogging on one axis with soft-limit step budget.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    pub fn start_continuous_jog(
        &self,
        axis: ConstrainedAxis,
        dir: i8,
        speed_mm_s: Option<f64>,
        profile: &MachineProfile,
    ) -> Result<u64, DaemonError> {
        let tel = self.session.telemetry();
        let env = &profile.capabilities.envelope_mm;
        let x_max = env.x_max_mm.value();
        let y_max = env.y_max_mm.value();
        let z_max = env.z_travel_mm.value();

        let (speed, max_mm) = match axis {
            ConstrainedAxis::X => {
                let lim = (profile.capabilities.motion_limits.max_jog_xy.value() / 60.0)
                    .min(MANUAL_MAX_SPEED_XY_MM_S);
                let spd = checked_profile_speed(
                    speed_mm_s.unwrap_or(self.default_jog_speed_xy_mm_s),
                    MANUAL_START_SPEED_MM_S,
                    lim,
                    "jog continu X",
                )?;
                let budget_mm = if self.is_axis_homed(Axis::X) {
                    if dir > 0 {
                        (x_max - tel.position_mm.x).max(0.0)
                    } else {
                        tel.position_mm.x.max(0.0)
                    }
                } else {
                    x_max
                };
                (spd, budget_mm)
            }
            ConstrainedAxis::Y => {
                let lim = (profile.capabilities.motion_limits.max_jog_xy.value() / 60.0)
                    .min(MANUAL_MAX_SPEED_XY_MM_S);
                let spd = checked_profile_speed(
                    speed_mm_s.unwrap_or(self.default_jog_speed_xy_mm_s),
                    MANUAL_START_SPEED_MM_S,
                    lim,
                    "jog continu Y",
                )?;
                let budget_mm = if self.is_axis_homed(Axis::Y) {
                    if dir > 0 {
                        (y_max - tel.position_mm.y).max(0.0)
                    } else {
                        tel.position_mm.y.max(0.0)
                    }
                } else {
                    y_max
                };
                (spd, budget_mm)
            }
            ConstrainedAxis::Z => {
                let lim = (profile.capabilities.motion_limits.max_jog_z.value() / 60.0)
                    .min(MANUAL_MAX_SPEED_Z_MM_S);
                let spd = checked_profile_speed(
                    speed_mm_s.unwrap_or(self.default_jog_speed_z_mm_s),
                    MANUAL_START_SPEED_MM_S,
                    lim,
                    "jog continu Z",
                )?;
                let effective_origin = self.effective_work_origin(&tel);
                let cur_work_z = tel.position_mm.z - effective_origin.z;
                let (z_trusted, z_surface) = self.effective_z_trust_and_surface(&tel);
                let budget_mm =
                    compute_continuous_z_budget_mm(dir, cur_work_z, z_max, z_trusted, z_surface);
                (spd, budget_mm)
            }
        };

        let max_steps = (max_mm * axis.steps_per_mm()).floor().max(0.0) as u32;
        self.session
            .start_continuous_jog(axis, dir, speed, Some(max_steps))
            .map_err(|e| DaemonError::Ipc(e.to_string()))
    }

    /// Renews the active continuous-jog client lease (`AUD-001`).
    #[must_use]
    pub fn renew_continuous_jog(&self, lease_id: u64) -> bool {
        self.session.renew_continuous_jog_lease(lease_id)
    }

    /// Sets both manual work origin X and Y together without altering physical position or Z0.
    pub fn set_work_origin_xy(&mut self, x_mm: f64, y_mm: f64) {
        self.work_origin_machine_mm.x = x_mm;
        self.work_origin_machine_mm.y = y_mm;
        self.machine_state.trust_xy_work_origin();
    }

    /// Sets strictly ONE horizontal work-origin axis (`Axis::X` or `Axis::Y`), keeping the
    /// independent trust state of the other axis untouched (`AUD-103`).
    pub fn set_work_origin_axis(&mut self, axis: Axis, position_mm: f64) {
        match axis {
            Axis::X => self.work_origin_machine_mm.x = position_mm,
            Axis::Y => self.work_origin_machine_mm.y = position_mm,
            Axis::Z => return,
        }
        self.machine_state.trust_work_origin_axis(axis);
    }

    /// Starts the `M12.2` two-pass XY machine homing cycle (`IN2` X prox, `IN3` Y prox).
    pub fn start_home_xy(&mut self, profile: &MachineProfile) -> Result<(), DaemonError> {
        if !profile.workshop.homing.x_has_switch || !profile.workshop.homing.y_has_switch {
            return Err(DaemonError::Ipc(
                "référencement XY refusé : capteurs X/Y non activés dans le profil machine"
                    .to_owned(),
            ));
        }
        let cfg = HomeXyConfig {
            max_x_travel_mm: profile.capabilities.envelope_mm.x_max_mm.value() + 50.0,
            max_y_travel_mm: profile.capabilities.envelope_mm.y_max_mm.value() + 50.0,
            ..HomeXyConfig::default()
        };
        self.session
            .start_home_xy(cfg)
            .map_err(|e| DaemonError::Ipc(e.to_string()))
    }

    /// Sets manual Z0 reference OR starts the `M12.2` double-touch motorized Z-plate probe (`IN1`).
    pub fn set_z_reference(
        &mut self,
        surface: ZReferenceSurface,
        method: ZEstablishmentMethod,
        profile: &MachineProfile,
    ) -> Result<(), DaemonError> {
        match method {
            ZEstablishmentMethod::ManualShimOrPaper => {
                // Invalidate any prior Z probe binding BEFORE attempting `0x81` so an older
                // successful probe can NEVER resurrect `Trusted` Z if this manual pose fails (`INT-AUDIT-02.2`).
                self.pending_z_probe = None;
                self.session.invalidate_z_probe_state();
                if let Err(err) = self.session.set_hardware_z_steps(0) {
                    self.machine_state.z_reference_trust = TrustLevel::Invalidated {
                        reason: format!("échec confirmation matérielle Z0 : {err}"),
                    };
                    return Err(DaemonError::Ipc(err.to_string()));
                }
                self.work_origin_machine_mm.z = 0.0;
                self.machine_state.z_reference_surface = Some(surface);
                self.machine_state.z_reference_trust = TrustLevel::Trusted;
                self.machine_state.z_establishment_method =
                    Some(ZEstablishmentMethod::ManualShimOrPaper);
                Ok(())
            }
            ZEstablishmentMethod::MotorizedZPlate => {
                self.start_z_probe(surface, profile).map(|_| ())
            }
        }
    }

    pub(crate) fn operation_id(&self) -> Option<u64> {
        self.session.active_operation_id()
    }

    pub(crate) fn start_z_probe(
        &mut self,
        surface: ZReferenceSurface,
        profile: &MachineProfile,
    ) -> Result<u64, DaemonError> {
        let Some(ref z_plate) = profile.workshop.z_plate else {
            return Err(DaemonError::Ipc(
                "palpage Z refusé : aucune platine Z configurée dans le profil machine".to_owned(),
            ));
        };
        if !z_plate.enabled {
            return Err(DaemonError::Ipc(
                "palpage Z refusé : platine Z désactivée dans le profil machine".to_owned(),
            ));
        }
        let approach_mm_s = (z_plate.approach_feed_mm_min.value() / 60.0).clamp(3.5, 8.0);
        let cfg = ProbeZConfig {
            plate_thickness_mm: z_plate.thickness_mm.value(),
            fast_speed_mm_s: approach_mm_s,
            slow_speed_mm_s: 3.5,
            max_travel_mm: profile
                .capabilities
                .envelope_mm
                .z_travel_mm
                .value()
                .min(130.0),
            ..ProbeZConfig::default()
        };
        // Admit the worker operation FIRST; only if accepted do we bind `(op_id, surface)`
        // and invalidate prior Z trust so a rejected start never misattributes an old probe!
        let op_id = self
            .session
            .start_probe_z(cfg)
            .map_err(|e| DaemonError::Ipc(e.to_string()))?;
        self.work_origin_machine_mm.z = 0.0;
        self.machine_state.z_reference_trust = TrustLevel::Invalidated {
            reason: "palpage Z en cours (attente confirmation fin de cycle)".to_owned(),
        };
        self.pending_z_probe = Some((op_id, surface));
        Ok(op_id)
    }

    /// Confirms tool & fixture readiness on live `MachineState`.
    pub fn confirm_tool_fixture(&mut self) {
        self.machine_state.tool_confirmed = true;
        self.machine_state.fixture_confirmed = true;
    }

    /// Starts automated `LEVEL 6 — DRY-RUN` execution of the loaded `ExecutionPlan` (`OUT == 0x00`).
    #[allow(clippy::cast_possible_truncation, clippy::too_many_lines)]
    pub fn start_dry_run_job(
        &self,
        plan: &ExecutionPlan,
        timeline: Option<&JobTimeline>,
        profile: &MachineProfile,
        contour_config: ContourConfig,
    ) -> Result<(), DaemonError> {
        if !self.dry_run_unlocked {
            return Err(DaemonError::Ipc(
                "exécution automatique refusée en LEVEL 5 : activez d’abord « Exécution à vide (LEVEL 6 · OUT=0) » dans le menu V2xx".to_owned(),
            ));
        }
        let tel = self.session.telemetry();
        let origin = self.effective_work_origin(&tel);
        let (z_trusted, z_surface) = self.effective_z_trust_and_surface(&tel);
        if self.machine_state.xy_work_origin_trust != TrustLevel::Trusted {
            return Err(DaemonError::Ipc(
                "origine XY (X0/Y0) non confirmée — posez X0/Y0 avant de lancer l’exécution à vide"
                    .to_owned(),
            ));
        }
        if !z_trusted {
            return Err(DaemonError::Ipc(
                "référence Z0 non confirmée — posez Z0 (haut en l’air pour M13) avant de démarrer"
                    .to_owned(),
            ));
        }

        let env = &profile.capabilities.envelope_mm;
        let x_max = env.x_max_mm.value();
        let y_max = env.y_max_mm.value();

        if let Some(bounds) = plan.bounds_mm {
            if self.is_axis_homed(Axis::X)
                && (origin.x + bounds.min.x < -0.1 || origin.x + bounds.max.x > x_max + 0.1)
            {
                return Err(DaemonError::Ipc(format!(
                    "hors enveloppe X : [{:.1}, {:.1}] mm sort de [0, {x_max:.0}] mm",
                    origin.x + bounds.min.x,
                    origin.x + bounds.max.x
                )));
            }
            if self.is_axis_homed(Axis::Y)
                && (origin.y + bounds.min.y < -0.1 || origin.y + bounds.max.y > y_max + 0.1)
            {
                return Err(DaemonError::Ipc(format!(
                    "hors enveloppe Y : [{:.1}, {:.1}] mm sort de [0, {y_max:.0}] mm",
                    origin.y + bounds.min.y,
                    origin.y + bounds.max.y
                )));
            }
            if z_surface == Some(ZReferenceSurface::Spoilboard) && origin.z + bounds.min.z < -0.1 {
                return Err(DaemonError::Ipc(format!(
                    "sécurité plateau : le programme descend à Z={:.2} mm sous Z0=Plateau",
                    origin.z + bounds.min.z
                )));
            }
            validate_machine_z_bounds(
                origin.z + bounds.min.z,
                origin.z + bounds.max.z,
                env.z_travel_mm.value(),
                z_surface,
                "programme",
            )?;
        }

        let start_work = Point3Mm {
            x: tel.position_mm.x - origin.x,
            y: tel.position_mm.y - origin.y,
            z: tel.position_mm.z - origin.z,
        };

        // 1. Reserve the worker FIRST (`INT-AUDIT-02.1`): if another job A is already running,
        //    we fail immediately WITHOUT touching or detaching job A's active journal!
        let token = self
            .session
            .reserve_dry_run_job(self.authority())
            .map_err(|e| DaemonError::Ipc(e.to_string()))?;
        let run_id = token.op_id();

        let mut job = build_live_dry_run_job(
            run_id,
            plan,
            timeline,
            profile,
            origin,
            start_work,
            tel.position_mm.z,
            contour_config,
        )?;
        if self.spindle_outputs_unlocked {
            apply_level7_spindle_settings(&mut job, plan, 0, origin, start_work, profile);
        }

        // 2. Open the exclusive per-run journal bound to `run_id` and active contour settings (`R-034`).
        //    If disk creation fails, `token` drops automatically and releases the worker reservation.
        {
            let mut guard = self
                .journal
                .lock()
                .map_err(|_| DaemonError::Ipc("verrou journal durable corrompu".to_owned()))?;
            guard.start_job_with_contour(
                run_id,
                plan,
                profile,
                self.authority(),
                contour_config,
            )?;
        }

        // 3. Dispatch the reserved job along with the worker-driven journal event channel.
        let event_tx = self.journal_event_tx.clone();
        if let Err(err) = self
            .session
            .launch_reserved_dry_run_job(token, job, event_tx)
        {
            if let Ok(mut guard) = self.journal.lock() {
                guard.abort_and_close_run(run_id);
            }
            return Err(DaemonError::Ipc(err.to_string()));
        }
        Ok(())
    }

    pub fn pause_job(&self) {
        self.record_journal(JournalRecordKind::PauseRequested, true);
        self.session.pause_job();
    }

    /// Prepares safe re-entry (`SafeZ -> paused XY`, `ST50` verified) after manual jog during pause (`M14`).
    pub fn prepare_reentry(&self) -> Result<(), DaemonError> {
        self.session
            .enqueue_pause_prepare_reentry()
            .map_err(|e| DaemonError::Ipc(e.to_string()))
    }

    /// Returns the durable journal directory used by live runs.
    #[must_use]
    pub fn journals_dir(&self) -> PathBuf {
        self.journal
            .lock()
            .map_or_else(|_| default_journal_dir(), |g| g.journals_dir.clone())
    }

    /// Returns the currently stored XY work origin in absolute machine coordinates (`mm`).
    #[must_use]
    pub const fn current_work_origin_xy(&self) -> (f64, f64) {
        (self.work_origin_machine_mm.x, self.work_origin_machine_mm.y)
    }

    /// Returns `(machine_position_mm, work_position_mm)` from the live V2xx controller and active live work origin (`R-031`).
    #[must_use]
    pub fn current_poses_mm(&self) -> (Point3Mm, Point3Mm) {
        let tel = self.session.telemetry();
        let origin = self.effective_work_origin(&tel);
        let machine = tel.position_mm;
        let work = Point3Mm {
            x: machine.x - origin.x,
            y: machine.y - origin.y,
            z: machine.z - origin.z,
        };
        (machine, work)
    }

    /// Returns the live reconciled physical `MachineState` snapshot used for recovery planning (`M14`).
    #[must_use]
    pub fn current_machine_state(&self) -> MachineState {
        let tel = self.session.telemetry();
        let mut machine_state = self.machine_state.clone();
        let faulted = !tel.connected || tel.in4_stop || tel.job_phase == LiveJobPhase::Faulted;
        if faulted {
            let reason = if !tel.connected {
                "perte de liaison USB contrôleur V2xx".to_owned()
            } else if tel.in4_stop {
                "arrêt d'urgence Stop (IN4) déclenché".to_owned()
            } else {
                "défaut d'exécution live".to_owned()
            };
            let inv = TrustLevel::Invalidated { reason };
            machine_state.homed_axes.insert(Axis::X, inv.clone());
            machine_state.homed_axes.insert(Axis::Y, inv.clone());
            machine_state.xy_work_origin_trust = inv.clone();
            machine_state.x_work_origin_trust = inv.clone();
            machine_state.y_work_origin_trust = inv.clone();
            machine_state.z_reference_trust = inv;
        } else {
            if tel.homing_xy_completed {
                machine_state
                    .homed_axes
                    .insert(Axis::X, TrustLevel::Trusted);
                machine_state
                    .homed_axes
                    .insert(Axis::Y, TrustLevel::Trusted);
            }
            let (z_trust, z_surface, z_method, _) = resolve_live_z_state(
                &self.machine_state,
                self.pending_z_probe,
                tel.z_probe_completed,
                tel.z_probe_completed_op_id,
            );
            machine_state.z_reference_trust = z_trust;
            machine_state.z_reference_surface = z_surface;
            machine_state.z_establishment_method = z_method;
        }
        machine_state.estop_active = Some(tel.in4_stop);
        machine_state.spindle_physically_stopped_known = false;
        machine_state
    }

    /// Starts a `LEVEL 6` guided recovery dry-run job from an inspected `RecoveryPlan` (`M14`).
    ///
    /// Strictly enforces:
    /// - `LEVEL 6` unlocked (`OUT == 0x00`),
    /// - `operator_checks_confirmed == true`,
    /// - full physical trust (`XY homed`, `X0`, `Y0`, `Z0`) reconciled after fault/disconnect,
    /// - plan bounds inside machine envelope,
    /// - zero replay of setup hooks (`C2`/`C3`/`C9`) + controlled `SafeZ -> XY -> Z` re-entry.
    #[allow(clippy::too_many_lines)]
    pub fn start_recovery_dry_run_job(
        &mut self,
        plan: &ExecutionPlan,
        timeline: Option<&JobTimeline>,
        profile: &MachineProfile,
        contour_config: ContourConfig,
        recovery: &RecoveryPlan,
        operator_checks_confirmed: bool,
    ) -> Result<(), DaemonError> {
        if !self.dry_run_unlocked {
            return Err(DaemonError::Ipc(
                "reprise guidée LEVEL 6 verrouillée — déverrouillez d'abord « Exécution à vide (LEVEL 6) »"
                    .to_owned(),
            ));
        }
        if !operator_checks_confirmed {
            return Err(DaemonError::Ipc(
                "toutes les vérifications opérateur de reprise doivent être confirmées avant de repartir"
                    .to_owned(),
            ));
        }
        let tel = self.session.telemetry();
        if !tel.connected {
            return Err(DaemonError::Ipc(
                "contrôleur ShopBot V2xx déconnecté — reconnectez avant de lancer la reprise"
                    .to_owned(),
            ));
        }
        if tel.in4_stop {
            return Err(DaemonError::Ipc(
                "bouton Stop (IN4) actif — relâchez-le avant la reprise".to_owned(),
            ));
        }
        if tel.outputs_low != 0 {
            return Err(DaemonError::Ipc(format!(
                "sorties contrôleur non nulles (OUT=0x{:02X}) — reprise LEVEL 6 refusée",
                tel.outputs_low
            )));
        }
        let ms = self.current_machine_state();
        if recovery.strategy == RecoveryStrategy::GuidedRecovery {
            if ms.homed_axes.get(&Axis::X) != Some(&TrustLevel::Trusted)
                || ms.homed_axes.get(&Axis::Y) != Some(&TrustLevel::Trusted)
            {
                return Err(DaemonError::Ipc(
                    "reprise guidée refusée : référencement XY (IN2/IN3) requis avant de repartir"
                        .to_owned(),
                ));
            }
            if ms.x_work_origin_trust != TrustLevel::Trusted
                || ms.y_work_origin_trust != TrustLevel::Trusted
            {
                return Err(DaemonError::Ipc(
                    "reprise guidée refusée : origine travail X0/Y0 requise avant de repartir"
                        .to_owned(),
                ));
            }
            if ms.z_reference_trust != TrustLevel::Trusted {
                return Err(DaemonError::Ipc(
                    "reprise guidée refusée : référence Z0 requise avant de repartir".to_owned(),
                ));
            }
        }
        let origin = self.effective_work_origin(&tel);
        let env = &profile.capabilities.envelope_mm;
        if let Some(bounds) = &plan.bounds_mm {
            let min_x = origin.x + bounds.min.x;
            let max_x = origin.x + bounds.max.x;
            let min_y = origin.y + bounds.min.y;
            let max_y = origin.y + bounds.max.y;
            if min_x < -0.5
                || max_x > env.x_max_mm.value() + 0.5
                || min_y < -0.5
                || max_y > env.y_max_mm.value() + 0.5
            {
                return Err(DaemonError::Ipc(format!(
                    "reprise refusée : le trajet déborde du plateau (X=[{min_x:.1}..{max_x:.1}], Y=[{min_y:.1}..{max_y:.1}])"
                )));
            }
        }

        let token = self
            .session
            .reserve_dry_run_job(self.authority())
            .map_err(|e| DaemonError::Ipc(e.to_string()))?;
        let run_id = token.op_id();

        let job = build_live_dry_run_recovery_job(
            run_id,
            plan,
            timeline,
            profile,
            origin,
            tel.position_mm,
            contour_config,
            recovery,
        )?;
        // Also enforce spoilboard protection when Z0 is established on Spoilboard.
        if ms.z_reference_surface == Some(ZReferenceSurface::Spoilboard) {
            validate_recovery_job_spoilboard(&job)?;
        }

        {
            let mut guard = self
                .journal
                .lock()
                .map_err(|_| DaemonError::Ipc("verrou journal durable corrompu".to_owned()))?;
            guard.start_job_with_contour_and_checkpoint(
                run_id,
                plan,
                profile,
                HardwareAuthorityLevel::Level6AutomatedNonCuttingJob,
                contour_config,
                recovery.last_confirmed_event,
                recovery.resume_from_event_index,
            )?;
        }

        if let Err(err) =
            self.session
                .launch_reserved_dry_run_job(token, job, self.journal_event_tx.clone())
        {
            if let Ok(mut guard) = self.journal.lock() {
                guard.abort_and_close_run(run_id);
            }
            return Err(DaemonError::Ipc(err.to_string()));
        }
        Ok(())
    }

    /// Resumes a `LEVEL 6` dry-run job ONLY once pause has been physically confirmed (`R-040`).
    pub fn resume_job(&self) -> Result<(), DaemonError> {
        self.session
            .resume_job()
            .map_err(|e| DaemonError::Ipc(e.to_string()))
    }

    pub fn abort_job(&self) {
        self.abort_job_with_signal(false);
    }

    /// Records the abort request and signals the worker unless the IPC fast-path already fired it (`AUD-101`).
    pub fn abort_job_with_signal(&self, stop_already_signaled: bool) {
        self.record_journal(JournalRecordKind::Aborted, true);
        if !stop_already_signaled {
            self.session.stop_motion();
        }
    }

    /// Stops held manual jogging on window blur WITHOUT interrupting an admitted or active job.
    pub fn stop_manual_jog_on_blur(&self) {
        if !self.has_active_job() {
            self.session.stop_jog_only();
        }
    }

    pub fn set_feed_override(&self, pct: u16) {
        self.record_journal(JournalRecordKind::FeedOverrideChanged(pct), false);
        self.session.set_feed_override_pct(pct);
    }

    /// Safe `LEVEL 6` post-job retract + optional park (strictly `OUT == 0x00`).
    #[allow(clippy::cast_possible_truncation)]
    pub fn run_post_job_park(&self, profile: &MachineProfile) -> Result<(), DaemonError> {
        let tel = self.session.telemetry();
        let park = profile.workshop.park_position_mm.unwrap_or(Point3Mm {
            x: 300.0,
            y: 1100.0,
            z: 80.0,
        });
        let safe_z = park
            .z
            .max(tel.position_mm.z)
            .min(profile.capabilities.envelope_mm.z_travel_mm.value());
        let mut segs = Vec::new();
        let dz = (safe_z * STEPS_PER_MM_Z).round() as i32 - tel.axis_steps[2];
        if dz > 0 {
            segs.push(ManualMoveSegment {
                delta_steps: [0, 0, dz],
                cruise_speed_mm_s: 20.0,
            });
        }
        if self.is_axis_homed(Axis::X) && self.is_axis_homed(Axis::Y) {
            let dx = (park.x * STEPS_PER_MM_XY).round() as i32 - tel.axis_steps[0];
            let dy = (park.y * STEPS_PER_MM_XY).round() as i32 - tel.axis_steps[1];
            if dx != 0 || dy != 0 {
                segs.push(ManualMoveSegment {
                    delta_steps: [dx, dy, 0],
                    cruise_speed_mm_s: 45.0,
                });
            }
        }
        if segs.is_empty() {
            return Ok(());
        }
        self.record_journal(
            JournalRecordKind::WorkflowStepExecuted {
                sequence: "post_job".to_owned(),
                step_index: 0,
                action: "level6_post_job_park".to_owned(),
                detail: "degagement Z + parcage OUT=0".to_owned(),
            },
            true,
        );
        self.session
            .enqueue_move_segments(segs)
            .map_err(|e| DaemonError::Ipc(e.to_string()))
    }

    /// Overlays live V2xx hardware telemetry (`ST50`) onto a `DaemonSnapshot`.
    ///
    /// Strictly matches `tel.job_plan_sha256` against `loaded_plan_sha256` so loading a second
    /// file B after job A finished starts B cleanly at `0 %` with B's own duration (`AUD-107`),
    /// while reconnecting to a still-active (`Running`/`Paused`) job A preserves A's progress!
    #[allow(clippy::cast_precision_loss, clippy::too_many_lines)]
    pub fn overlay_snapshot(
        &self,
        snap: &mut DaemonSnapshot,
        timeline: Option<&JobTimeline>,
        loaded_plan_sha256: Option<&str>,
    ) {
        let tel = self.session.telemetry();
        let journal_err = self
            .journal
            .lock()
            .ok()
            .and_then(|guard| guard.last_journal_error.clone());
        snap.live_mode = true;
        // PreflightReport describes the fake controller. L6 checks live trust and bounds at admission.
        snap.preflight = None;
        snap.live_dry_run_unlocked = self.dry_run_unlocked;
        snap.live_spindle_unlocked = self.spindle_outputs_unlocked;
        snap.live_outputs_disarm_state = tel.outputs_disarm_state;
        snap.live_inhibited_outputs = tel.inhibited_outputs_count;
        snap.position_provenance = tel.position_provenance;
        snap.live_moving = tel.moving;
        snap.live_last_error = tel.last_error.clone().or(journal_err);
        snap.live_active_operation.clone_from(&tel.active_operation);
        snap.live_plate_reminder = tel.z_probe_plate_reminder;
        snap.live_homing_repeatability_mm = tel.homing_xy_repeatability_mm;
        snap.live_z_probe_repeatability_mm = tel.z_probe_repeatability_mm;
        snap.v2xx_diagnostics = crate::V2xxDiagnosticSnapshotDto {
            source_mode: "live_usb".to_owned(),
            st50_raw_hex: tel.last_st50_raw_hex.clone(),
            st50_observed_epoch_ms: tel.last_st50_observed_epoch_ms,
            st50_firmware_version: tel.last_st50_raw_hex.as_ref().map(|_| tel.firmware_version),
            st50_inputs_low: tel.last_st50_raw_hex.as_ref().map(|_| tel.inputs_low),
            st50_inputs_high: tel.last_st50_raw_hex.as_ref().map(|_| tel.inputs_high),
            st50_outputs_low: tel.last_st50_raw_hex.as_ref().map(|_| tel.outputs_low),
            st50_axis_steps: tel
                .last_st50_raw_hex
                .as_ref()
                .map(|_| tel.last_st50_axis_steps),
            st50_stream_summary: tel.last_st50_stream_summary,
            st50_analog_raw: tel.last_st50_analog_raw,
            st50_total_steps_mod65536: tel.last_st50_total_steps_mod65536,
            com7_rpm_setpoint: tel.spindle_rpm_confirmed,
            com7_source: tel
                .spindle_rpm_confirmed
                .map(|_| "com7_modbus_0x0023".to_owned()),
            com7_observed_epoch_ms: tel.spindle_rpm_observed_epoch_ms,
            buffer_capacity_slots: 8,
            buffer_free_slots: tel.last_buffer_free_slots,
            buffer_occupied_slots: tel.last_buffer_free_slots.map(|f| 8_u8.saturating_sub(f)),
            buffer_source: tel.last_buffer_source.clone(),
            buffer_observed_epoch_ms: tel.last_buffer_observed_epoch_ms,
            blocks_buffered_total: tel.blocks_buffered_total,
            blocks_confirmed_total: tel.blocks_confirmed_total,
        };
        snap.authority = self.authority();
        LiveManualV2xxTransport
            .transport_name()
            .clone_into(&mut snap.transport_name);
        snap.dust_active = (tel.outputs_low & 0xF0) != 0;

        snap.controller_state.connection = if tel.connected {
            ControllerConnection::ConnectedActive
        } else {
            ControllerConnection::Faulted
        };
        snap.controller_state.firmware_version = Some(tel.firmware_version.to_string());

        let effective_origin = self.effective_work_origin(&tel);

        // Report work coordinates (`machine - work_origin`) matching the daemon & UI convention.
        let work_pos = Point3Mm {
            x: tel.position_mm.x - effective_origin.x,
            y: tel.position_mm.y - effective_origin.y,
            z: tel.position_mm.z - effective_origin.z,
        };
        snap.controller_state.reported_position_mm = Some(work_pos);

        snap.controller_state.reported_inputs.clear();
        snap.controller_state
            .reported_inputs
            .insert(1, tel.in1_z_plate);
        snap.controller_state
            .reported_inputs
            .insert(2, tel.in2_x_prox);
        snap.controller_state
            .reported_inputs
            .insert(3, tel.in3_y_prox);
        snap.controller_state
            .reported_inputs
            .insert(4, tel.in4_stop);

        snap.controller_state.reported_outputs.clear();
        snap.controller_state
            .reported_outputs
            .insert(1, (tel.outputs_low & 0x01) != 0);
        snap.controller_state
            .reported_outputs
            .insert(4, (tel.outputs_low & 0x08) != 0);

        snap.machine_state = self.current_machine_state();

        let job_applies_to_loaded = live_job_matches_loaded_plan(
            tel.job_phase,
            tel.job_plan_sha256.as_deref(),
            loaded_plan_sha256,
        );

        snap.execution_state.lifecycle = if tel.in4_stop || !tel.connected {
            ExecutionLifecycle::Faulted
        } else if !job_applies_to_loaded {
            if loaded_plan_sha256.is_some() {
                ExecutionLifecycle::Loaded
            } else {
                ExecutionLifecycle::Idle
            }
        } else {
            match tel.job_phase {
                LiveJobPhase::Running if self.session.pause_pending() => {
                    ExecutionLifecycle::PauseRequested
                }
                LiveJobPhase::Running => ExecutionLifecycle::Running,
                LiveJobPhase::Paused
                    if tel.pause_manual_jog_occurred && !tel.pause_reentry_verified =>
                {
                    ExecutionLifecycle::ManualIntervention
                }
                LiveJobPhase::Paused
                    if tel.pause_manual_jog_occurred && tel.pause_reentry_verified =>
                {
                    ExecutionLifecycle::ResumePreparation
                }
                LiveJobPhase::Paused => ExecutionLifecycle::PauseConfirmed,
                LiveJobPhase::Completed => ExecutionLifecycle::Completed,
                LiveJobPhase::Aborted => ExecutionLifecycle::Aborted,
                LiveJobPhase::Faulted => ExecutionLifecycle::Faulted,
                LiveJobPhase::Idle => {
                    if loaded_plan_sha256.is_some() {
                        ExecutionLifecycle::Loaded
                    } else {
                        ExecutionLifecycle::Idle
                    }
                }
            }
        };

        let display_events = if job_applies_to_loaded {
            tel.job_projected_events.max(tel.job_confirmed_events)
        } else {
            0
        };
        if job_applies_to_loaded && tel.job_total_events > 0 {
            snap.completed_event_index = display_events;
            snap.execution_state.total_events = tel.job_total_events as u64;
            // `last_confirmed_event` uses STRICTLY physically confirmed ST50 events (NEVER ACK6 projection!).
            snap.execution_state.last_confirmed_event = if tel.job_confirmed_events > 0 {
                Some(fabsbp_core::EventId(tel.job_confirmed_events as u64))
            } else {
                None
            };
        } else {
            snap.completed_event_index = 0;
            snap.execution_state.last_confirmed_event = None;
        }

        // Plan-based progress & shared `O(1)` ETA (scales cutting segments ONLY, NEVER pauses/rapids!).
        let live_eta = timeline.map(|tl| {
            let completed_idx = if !job_applies_to_loaded {
                None
            } else if tel.job_phase == LiveJobPhase::Completed {
                tl.entries.len().checked_sub(1)
            } else if display_events > 0 && !tl.entries.is_empty() {
                Some((display_events - 1).min(tl.entries.len() - 1))
            } else {
                None
            };
            let elapsed_s = if job_applies_to_loaded {
                tel.job_elapsed_active_s
            } else {
                0.0
            };
            let paused_s = if job_applies_to_loaded {
                tel.job_paused_s
            } else {
                0.0
            };
            let mut eta = compute_runtime_eta(
                tl,
                completed_idx,
                elapsed_s,
                paused_s,
                tel.feed_override_pct,
                None,
            );
            if job_applies_to_loaded && tel.active_operation.is_some() {
                eta.current_operation.clone_from(&tel.active_operation);
            }
            eta
        });

        if let Some(ref mut engine_tel) = snap.engine_telemetry {
            engine_tel.lifecycle = snap.execution_state.lifecycle;
            engine_tel.feed_override_pct = tel.feed_override_pct;
            engine_tel.manual_jog_during_pause = tel.pause_manual_jog_occurred;
            engine_tel.reentry_verified = tel.pause_reentry_verified;
            engine_tel.blocks_buffered_total = tel.blocks_buffered_total;
            engine_tel.blocks_confirmed_total = tel.blocks_confirmed_total;
            engine_tel.work_origin_machine_mm = effective_origin;
            engine_tel.controller_state = snap.controller_state.clone();
            engine_tel.machine_state = snap.machine_state.clone();
            // Report strictly Modbus-confirmed COM7 RPM (`None` if not confirmed; NEVER fabricated).
            engine_tel.spindle_rpm_confirmed = tel.spindle_rpm_confirmed;
            if live_eta.is_some() {
                engine_tel.eta = live_eta;
            }
        }
    }

    fn is_axis_homed(&self, axis: Axis) -> bool {
        if matches!(axis, Axis::X | Axis::Y) && self.session.telemetry().homing_xy_completed {
            return true;
        }
        matches!(
            self.machine_state.homed_axes.get(&axis),
            Some(TrustLevel::Trusted)
        )
    }

    fn check_soft_limits(
        &self,
        target_machine: Point3Mm,
        delta: Point3Mm,
        profile: &MachineProfile,
    ) -> Result<(), DaemonError> {
        let env = &profile.capabilities.envelope_mm;
        let x_max = env.x_max_mm.value();
        let y_max = env.y_max_mm.value();
        let z_max = env.z_travel_mm.value();

        // Always block single commands exceeding total physical axis travel even before homing.
        if delta.x.abs() > x_max + 0.01 {
            return Err(DaemonError::Ipc(format!(
                "course demandée X ({:.1} mm) dépasse la course utile ({x_max:.1} mm)",
                delta.x
            )));
        }
        if delta.y.abs() > y_max + 0.01 {
            return Err(DaemonError::Ipc(format!(
                "course demandée Y ({:.1} mm) dépasse la course utile ({y_max:.1} mm)",
                delta.y
            )));
        }
        if delta.z.abs() > z_max + 0.01 {
            return Err(DaemonError::Ipc(format!(
                "course demandée Z ({:.1} mm) dépasse la course utile ({z_max:.1} mm)",
                delta.z
            )));
        }

        // Enforce strict machine envelope soft limits whenever XY axes are homed.
        if self.is_axis_homed(Axis::X)
            && (target_machine.x < -0.05 || target_machine.x > x_max + 0.05)
        {
            return Err(DaemonError::Ipc(format!(
                "butée logicielle X atteinte : cible {:.2} mm hors [0, {x_max:.1}] mm",
                target_machine.x
            )));
        }
        if self.is_axis_homed(Axis::Y)
            && (target_machine.y < -0.05 || target_machine.y > y_max + 0.05)
        {
            return Err(DaemonError::Ipc(format!(
                "butée logicielle Y atteinte : cible {:.2} mm hors [0, {y_max:.1}] mm",
                target_machine.y
            )));
        }
        // Protect spoilboard when Z0 is established on Spoilboard (never dive below Z = 0).
        let tel = self.session.telemetry();
        let (z_trusted, z_surface) = self.effective_z_trust_and_surface(&tel);
        if z_trusted && z_surface == Some(ZReferenceSurface::Spoilboard) && target_machine.z < -0.05
        {
            return Err(DaemonError::Ipc(format!(
                "butée plateau Z : cible Z={:.2} mm sous le martyr (Z0=Plateau)",
                target_machine.z
            )));
        }
        Ok(())
    }

    fn effective_z_trust_and_surface(
        &self,
        tel: &LiveV2xxTelemetry,
    ) -> (bool, Option<ZReferenceSurface>) {
        let (trust, surface, _, _) = resolve_live_z_state(
            &self.machine_state,
            self.pending_z_probe,
            tel.z_probe_completed,
            tel.z_probe_completed_op_id,
        );
        (trust == TrustLevel::Trusted, surface)
    }

    /// Returns `true` when a `LEVEL 6` dry-run job is admitted (even pre-pickup), running, or paused (`INT-AUDIT-02.2`).
    #[must_use]
    pub fn has_active_job(&self) -> bool {
        self.session.has_active_job_or_admitted()
    }
}

pub(crate) fn dry_run_kinematics(profile: &MachineProfile) -> (f64, f64, AxisDynamics) {
    let kin = profile
        .capabilities
        .motion_limits
        .resolved_axis_kinematics();
    let max_xy = (profile.capabilities.motion_limits.max_jog_xy.value() / 60.0)
        .min(MANUAL_MAX_SPEED_XY_MM_S);
    let max_z =
        (profile.capabilities.motion_limits.max_jog_z.value() / 60.0).min(MANUAL_MAX_SPEED_Z_MM_S);
    let axis_dynamics = AxisDynamics {
        max_speed_mm_s: [
            kin.max_speed_mm_s[0].min(max_xy),
            kin.max_speed_mm_s[1].min(max_xy),
            kin.max_speed_mm_s[2].min(max_z),
        ],
        max_accel_mm_s2: kin.max_accel_mm_s2,
        ramp_profile: RampProfile::Trapezoidal,
    };

    (max_xy, max_z, axis_dynamics)
}

/// Pure builder constructing a `LiveDryRunJob` with the active profile kinematics and
/// contour settings shared identically with preview and journal (`R-034`, `R-035`).
#[allow(clippy::cast_possible_truncation, clippy::too_many_arguments)]
pub fn build_live_dry_run_job(
    run_id: u64,
    plan: &ExecutionPlan,
    timeline: Option<&JobTimeline>,
    profile: &MachineProfile,
    origin: Point3Mm,
    start_work: Point3Mm,
    current_z_machine_mm: f64,
    contour_config: ContourConfig,
) -> Result<LiveDryRunJob, DaemonError> {
    let env = &profile.capabilities.envelope_mm;
    let (max_xy, max_z, axis_dynamics) = dry_run_kinematics(profile);
    let _ = checked_profile_speed(max_xy, V2XX_MIN_ENCODABLE_SPEED_MM_S, max_xy, "plafond XY")?;
    let _ = checked_profile_speed(max_z, V2XX_MIN_ENCODABLE_SPEED_MM_S, max_z, "plafond Z")?;

    for cap in axis_dynamics.max_speed_mm_s {
        checked_profile_speed(
            cap,
            V2XX_MIN_ENCODABLE_SPEED_MM_S,
            cap,
            "plafond de coupe par axe",
        )?;
    }

    let contour_issues = validate_contour_config(&contour_config, None);
    if !contour_issues.is_empty() {
        return Err(DaemonError::Ipc(format!(
            "configuration de contour invalide avant exécution : {}",
            contour_issues.join(" ; ")
        )));
    }

    let steps = compile_plan_to_dry_run_steps(plan, origin, start_work, max_xy, max_z);
    let safe_z_work = plan
        .metadata_hints
        .declared_safe_z_mm
        .unwrap_or(25.0)
        .max(20.0);
    let safe_z_machine = (origin.z + safe_z_work).max(current_z_machine_mm);
    validate_machine_z_bounds(
        current_z_machine_mm.min(safe_z_machine),
        safe_z_machine,
        env.z_travel_mm.value(),
        None,
        "dégagement SafeZ",
    )?;
    let safe_z_machine_steps = (safe_z_machine * STEPS_PER_MM_Z).round() as i32;
    let planned_duration_s = timeline.map_or(0.0, |tl| tl.total_planned_s);

    Ok(LiveDryRunJob {
        run_id,
        source_file: plan.source_file.clone(),
        plan_sha256: plan.plan_sha256.clone(),
        total_plan_events: plan.events.len(),
        initial_confirmed_events: 0,
        planned_duration_s,
        safe_z_machine_steps,
        max_xy_mm_s: max_xy,
        max_z_mm_s: max_z,
        contour_config,
        axis_dynamics,
        allow_spindle_outputs: false,
        allowed_outputs_mask: 0,
        spindle_warmup_s: u8::try_from(profile.capabilities.spindle.warmup_seconds).unwrap_or(2),
        min_spindle_rpm: u16::try_from(profile.capabilities.spindle.min_rpm.value())
            .unwrap_or(6_000),
        max_spindle_rpm: u16::try_from(profile.capabilities.spindle.max_rpm.value())
            .unwrap_or(18_000),
        steps,
    })
}

/// Upgrades a `LiveDryRunJob` to `LEVEL 7 — SPINDLE & OUTPUTS` (`M15`), translating `SpindleIntent`
/// events into verified `COM7` + `OUT1`/`OUT4` steps instead of `InhibitedOutput`.
pub fn apply_level7_spindle_settings(
    job: &mut LiveDryRunJob,
    plan: &ExecutionPlan,
    start_event_index: usize,
    origin: Point3Mm,
    start_work: Point3Mm,
    profile: &MachineProfile,
) {
    job.allow_spindle_outputs = true;
    job.allowed_outputs_mask = LEVEL7_SPINDLE_OUTPUT_MASK;
    job.spindle_warmup_s = u8::try_from(profile.capabilities.spindle.warmup_seconds).unwrap_or(2);
    job.min_spindle_rpm =
        u16::try_from(profile.capabilities.spindle.min_rpm.value()).unwrap_or(6_000);
    job.max_spindle_rpm =
        u16::try_from(profile.capabilities.spindle.max_rpm.value()).unwrap_or(18_000);
    let (max_xy, max_z, _) = dry_run_kinematics(profile);
    job.steps = compile_plan_slice_to_steps_with_spindle(
        plan,
        start_event_index,
        origin,
        start_work,
        max_xy,
        max_z,
        true,
    );
}

/// Validates machine-frame Z bounds against the configured Z axis travel (`AUD-004`).
///
/// Explicitly allows valid negative work Z values (e.g. `Z0 = StockTop`, `work Z = -5 mm`)
/// after transformation into machine coordinates, while refusing any target exceeding
/// `z_travel_mm` or spanning more than `z_travel_mm`, or diving under `Spoilboard`.
pub fn validate_machine_z_bounds(
    min_z_machine_mm: f64,
    max_z_machine_mm: f64,
    z_travel_mm: f64,
    z_surface: Option<ZReferenceSurface>,
    context: &str,
) -> Result<(), DaemonError> {
    if !min_z_machine_mm.is_finite() || !max_z_machine_mm.is_finite() {
        return Err(DaemonError::Ipc(format!(
            "cote Z machine non finie ({context})"
        )));
    }
    if max_z_machine_mm > z_travel_mm + 0.1 {
        return Err(DaemonError::Ipc(format!(
            "hors course Z ({context}) : cible Z={max_z_machine_mm:.2} mm dépasse la course utile configurée ({z_travel_mm:.1} mm)"
        )));
    }
    if min_z_machine_mm < -z_travel_mm - 0.1 {
        return Err(DaemonError::Ipc(format!(
            "hors course Z basse ({context}) : cible Z={min_z_machine_mm:.2} mm hors course utile (-{z_travel_mm:.1} mm)"
        )));
    }
    let span = max_z_machine_mm - min_z_machine_mm;
    if span > z_travel_mm + 0.1 {
        return Err(DaemonError::Ipc(format!(
            "amplitude Z ({context}) : [{min_z_machine_mm:.2}..{max_z_machine_mm:.2}] mm ({span:.2} mm) dépasse la course utile ({z_travel_mm:.1} mm)"
        )));
    }
    if z_surface == Some(ZReferenceSurface::Spoilboard) && min_z_machine_mm < -0.1 {
        return Err(DaemonError::Ipc(format!(
            "sécurité plateau ({context}) : cible Z={min_z_machine_mm:.2} mm sous Z0=Plateau"
        )));
    }
    Ok(())
}

fn validate_recovery_job_spoilboard(job: &LiveDryRunJob) -> Result<(), DaemonError> {
    for step in &job.steps {
        let z_mm = match step {
            LiveDryRunStep::Linear { target_steps, .. }
            | LiveDryRunStep::ReentryMove { target_steps, .. } => steps_to_mm(*target_steps).z,
            LiveDryRunStep::Arc {
                target_machine_mm, ..
            } => target_machine_mm.z,
            _ => continue,
        };
        if z_mm < -0.1 {
            return Err(DaemonError::Ipc(format!(
                "sécurité plateau reprise : cible Z={z_mm:.2} mm sous Z0=Plateau"
            )));
        }
    }
    Ok(())
}

/// Provenance filter separating offline simulation journals from real hardware runs (`AUD-006`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JournalProvenanceFilter {
    /// Real machine recovery: strictly accept ONLY hardware journals (`authority >= LEVEL 6`).
    LiveHardwareOnly,
    /// Offline simulation recovery: strictly accept ONLY simulated journals (`LEVEL 0`).
    SimulationOnly,
}

/// Result of evaluating the latest interrupted durable journal against the active `.sbp`,
/// machine profile, and contour settings (`M14` scenarios 4 & 5).
#[derive(Debug, Clone, PartialEq)]
pub struct InterruptedJournalAssessment {
    pub journal_path: PathBuf,
    pub journal_file_name: String,
    pub plan: Option<RecoveryPlan>,
    pub refusal_reason: Option<String>,
}

/// Scans `journals_dir` for the most recent interrupted (non-completed) durable journal matching
/// `provenance_filter` and evaluates it against `plan`, `profile`, `contour_config`, and
/// `current_machine_state` (`M14`, `AUD-006`).
#[must_use]
#[allow(clippy::too_many_arguments)]
pub fn evaluate_latest_interrupted_journal(
    journals_dir: &Path,
    plan: &ExecutionPlan,
    profile: &MachineProfile,
    contour_config: ContourConfig,
    current_machine_state: &MachineState,
    failure_class: FailureClass,
    dismissed_paths: &[PathBuf],
    provenance_filter: JournalProvenanceFilter,
) -> Option<InterruptedJournalAssessment> {
    let entries = std::fs::read_dir(journals_dir).ok()?;
    let mut candidates: Vec<(std::time::SystemTime, PathBuf)> = entries
        .filter_map(Result::ok)
        .map(|entry| {
            let path = entry.path();
            let mtime = entry
                .metadata()
                .and_then(|m| m.modified())
                .unwrap_or(UNIX_EPOCH);
            (mtime, path)
        })
        .filter(|(_, path)| {
            path.extension().and_then(|ext| ext.to_str()) == Some("ndjson")
                && !dismissed_paths.iter().any(|d| d == path)
        })
        .collect();
    // Sort strictly newest first (by modification time, then filename tie-breaker).
    candidates.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)));
    let candidates: Vec<PathBuf> = candidates.into_iter().map(|(_, p)| p).collect();

    let expected_authority = match provenance_filter {
        JournalProvenanceFilter::LiveHardwareOnly => {
            HardwareAuthorityLevel::Level6AutomatedNonCuttingJob
        }
        JournalProvenanceFilter::SimulationOnly => HardwareAuthorityLevel::Level0OfflineOnly,
    };

    let current_identity = JobIdentity {
        job_id: plan.source_file.clone(),
        source_sha256: plan.source_sha256.clone(),
        plan_sha256: plan.plan_sha256.clone(),
        compiler_version: plan.compiler_version.clone(),
        profile_id: profile.id.clone(),
        profile_revision: profile.revision,
        profile_sha256: Some(fabsbp_profile::profile_sha256(profile)),
        contour_mode: Some(contour_config.mode.journal_tag()),
        contour_tolerance_um: contour_config.mode.tolerance_um(),
        arc_chord_tolerance_um: contour_config.chord_tolerance_um(),
        authority_at_start: expected_authority,
    };

    for path in candidates {
        let Ok(replay) = load_journal(&path) else {
            continue;
        };
        if replay.completed {
            continue;
        }
        // Strictly separate simulation journals (`LEVEL 0`) from real hardware journals (`AUD-006`).
        let provenance_matches = match provenance_filter {
            JournalProvenanceFilter::LiveHardwareOnly => {
                replay.identity.authority_at_start
                    >= HardwareAuthorityLevel::Level6AutomatedNonCuttingJob
            }
            JournalProvenanceFilter::SimulationOnly => {
                replay.identity.authority_at_start == HardwareAuthorityLevel::Level0OfflineOnly
            }
        };
        if !provenance_matches {
            continue;
        }
        // Skip empty / never-started journals that only contain a JobLoaded header.
        let had_execution_activity = replay.last_confirmed_event.is_some()
            || replay.paused_cleanly
            || replay.jogged_during_pause
            || replay.controller_lost
            || replay.aborted;
        if !had_execution_activity {
            continue;
        }
        let file_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("journal.ndjson")
            .to_owned();
        match plan_recovery(
            plan,
            &current_identity,
            &replay,
            failure_class,
            current_machine_state,
            0.0,
        ) {
            Ok(recovery_plan) => {
                return Some(InterruptedJournalAssessment {
                    journal_path: path,
                    journal_file_name: file_name,
                    plan: Some(recovery_plan),
                    refusal_reason: None,
                });
            }
            Err(JournalError::IdentityMismatch(reason)) => {
                return Some(InterruptedJournalAssessment {
                    journal_path: path,
                    journal_file_name: file_name,
                    plan: None,
                    refusal_reason: Some(reason),
                });
            }
            Err(_) => {}
        }
    }
    None
}

/// Pure builder constructing a `LEVEL 6` dry-run recovery job from an inspected `RecoveryPlan` (`M14`).
///
/// Guarantees:
/// - Validates the FULL machine-frame XYZ envelope across retract, re-entry, and EVERY remaining
///   move BEFORE admission (`AUD-004`),
/// - Prepends dedicated `LiveDryRunStep::ReentryMove` steps (`SafeZ` -> entry `XY` -> entry `Z`)
///   that NEVER advance `.sbp` event confirmation (`AUD-005`),
/// - Never replays any event `< recovery.resume_from_event_index` (zero `C2`/`C3`/`C9` setup hooks),
/// - Preserves exact modal `MS`/`JS` speeds and contour/dynamics settings.
#[allow(
    clippy::cast_possible_truncation,
    clippy::too_many_arguments,
    clippy::too_many_lines
)]
pub fn build_live_dry_run_recovery_job(
    run_id: u64,
    plan: &ExecutionPlan,
    timeline: Option<&JobTimeline>,
    profile: &MachineProfile,
    origin: Point3Mm,
    current_machine_mm: Point3Mm,
    contour_config: ContourConfig,
    recovery: &RecoveryPlan,
) -> Result<LiveDryRunJob, DaemonError> {
    if recovery.resume_from_event_index >= plan.events.len() {
        return Err(DaemonError::Ipc(
            "aucun événement restant à exécuter dans le plan de reprise".to_owned(),
        ));
    }
    let env = &profile.capabilities.envelope_mm;
    let x_max = env.x_max_mm.value();
    let y_max = env.y_max_mm.value();
    let z_max = env.z_travel_mm.value();
    let (max_xy, max_z, axis_dynamics) = dry_run_kinematics(profile);
    let _ = checked_profile_speed(max_xy, V2XX_MIN_ENCODABLE_SPEED_MM_S, max_xy, "plafond XY")?;
    let _ = checked_profile_speed(max_z, V2XX_MIN_ENCODABLE_SPEED_MM_S, max_z, "plafond Z")?;
    for cap in axis_dynamics.max_speed_mm_s {
        checked_profile_speed(
            cap,
            V2XX_MIN_ENCODABLE_SPEED_MM_S,
            cap,
            "plafond de coupe par axe",
        )?;
    }
    let contour_issues = validate_contour_config(&contour_config, None);
    if !contour_issues.is_empty() {
        return Err(DaemonError::Ipc(format!(
            "configuration de contour invalide avant reprise : {}",
            contour_issues.join(" ; ")
        )));
    }

    let safe_z_work = plan
        .metadata_hints
        .declared_safe_z_mm
        .unwrap_or(25.0)
        .max(20.0);
    let safe_z_machine = (origin.z + safe_z_work).max(current_machine_mm.z);
    validate_machine_z_bounds(
        current_machine_mm.z.min(safe_z_machine),
        safe_z_machine,
        z_max,
        None,
        "dégagement SafeZ de reprise",
    )?;
    let safe_z_machine_steps = (safe_z_machine * STEPS_PER_MM_Z).round() as i32;

    let entry_work = recovery.restored_program_state.logical_position_mm;
    let entry_machine = Point3Mm {
        x: origin.x + entry_work.x,
        y: origin.y + entry_work.y,
        z: origin.z + entry_work.z,
    };
    if entry_machine.x < -0.5
        || entry_machine.x > x_max + 0.5
        || entry_machine.y < -0.5
        || entry_machine.y > y_max + 0.5
    {
        return Err(DaemonError::Ipc(format!(
            "reprise refusée : point de ré-entrée XY ({:.2}, {:.2}) hors plateau [0..{x_max:.0}] × [0..{y_max:.0}] mm",
            entry_machine.x, entry_machine.y
        )));
    }
    let mut min_z_machine = current_machine_mm
        .z
        .min(safe_z_machine)
        .min(entry_machine.z);
    let mut max_z_machine = current_machine_mm
        .z
        .max(safe_z_machine)
        .max(entry_machine.z);
    validate_machine_z_bounds(
        min_z_machine,
        max_z_machine,
        z_max,
        None,
        "point de ré-entrée reprise",
    )?;

    let entry_steps = [
        (entry_machine.x * STEPS_PER_MM_XY).round() as i32,
        (entry_machine.y * STEPS_PER_MM_XY).round() as i32,
        (entry_machine.z * STEPS_PER_MM_Z).round() as i32,
    ];
    let cur_steps = [
        (current_machine_mm.x * STEPS_PER_MM_XY).round() as i32,
        (current_machine_mm.y * STEPS_PER_MM_XY).round() as i32,
        (current_machine_mm.z * STEPS_PER_MM_Z).round() as i32,
    ];

    let xy_reentry_speed = 25.0_f64.clamp(V2XX_MIN_ENCODABLE_SPEED_MM_S, max_xy);
    let z_reentry_speed = 12.0_f64.clamp(V2XX_MIN_ENCODABLE_SPEED_MM_S, max_z);

    let mut steps = Vec::new();

    // 1. Retract Z to SafeZ before any horizontal move (preparatory — NEVER advances SBP cursor, `AUD-005`).
    if cur_steps[2] < safe_z_machine_steps {
        steps.push(LiveDryRunStep::ReentryMove {
            stage: "retract_safe_z".to_owned(),
            target_steps: [cur_steps[0], cur_steps[1], safe_z_machine_steps],
            feed_mm_s: z_reentry_speed,
        });
    }
    // 2. Position XY at SafeZ above the recovery entry pose.
    steps.push(LiveDryRunStep::ReentryMove {
        stage: "position_xy_at_safe_z".to_owned(),
        target_steps: [entry_steps[0], entry_steps[1], safe_z_machine_steps],
        feed_mm_s: xy_reentry_speed,
    });
    // 3. Controlled Z descent to the exact entry Z pose.
    if safe_z_machine_steps != entry_steps[2] {
        steps.push(LiveDryRunStep::ReentryMove {
            stage: "plunge_to_entry_z".to_owned(),
            target_steps: entry_steps,
            feed_mm_s: z_reentry_speed,
        });
    }

    // 4. Append strictly the remaining plan events from `resume_from_event_index..` and validate
    //    EVERY machine-frame target against the configured XYZ envelope (`AUD-004`).
    let remaining = compile_plan_slice_to_dry_run_steps(
        plan,
        recovery.resume_from_event_index,
        origin,
        entry_work,
        max_xy,
        max_z,
    );
    for step in &remaining {
        let (target_mm, source_line) = match step {
            LiveDryRunStep::Linear {
                target_steps,
                source_line,
                ..
            } => (steps_to_mm(*target_steps), *source_line),
            LiveDryRunStep::Arc {
                target_machine_mm,
                source_line,
                ..
            } => (*target_machine_mm, *source_line),
            _ => continue,
        };
        if target_mm.x < -0.5
            || target_mm.x > x_max + 0.5
            || target_mm.y < -0.5
            || target_mm.y > y_max + 0.5
        {
            return Err(DaemonError::Ipc(format!(
                "reprise refusée : cible XY ligne {source_line} ({:.2}, {:.2}) hors plateau [0..{x_max:.0}] × [0..{y_max:.0}] mm",
                target_mm.x, target_mm.y
            )));
        }
        min_z_machine = min_z_machine.min(target_mm.z);
        max_z_machine = max_z_machine.max(target_mm.z);
        validate_machine_z_bounds(
            min_z_machine,
            max_z_machine,
            z_max,
            None,
            &format!("reprise ligne {source_line}"),
        )?;
    }
    steps.extend(remaining);

    let planned_duration_s = timeline.map_or(0.0, |tl| tl.total_planned_s);

    Ok(LiveDryRunJob {
        run_id,
        source_file: plan.source_file.clone(),
        plan_sha256: plan.plan_sha256.clone(),
        total_plan_events: plan.events.len(),
        initial_confirmed_events: recovery.resume_from_event_index,
        planned_duration_s,
        safe_z_machine_steps,
        max_xy_mm_s: max_xy,
        max_z_mm_s: max_z,
        contour_config,
        axis_dynamics,
        allow_spindle_outputs: false,
        allowed_outputs_mask: 0,
        spindle_warmup_s: u8::try_from(profile.capabilities.spindle.warmup_seconds).unwrap_or(2),
        min_spindle_rpm: u16::try_from(profile.capabilities.spindle.min_rpm.value())
            .unwrap_or(6_000),
        max_spindle_rpm: u16::try_from(profile.capabilities.spindle.max_rpm.value())
            .unwrap_or(18_000),
        steps,
    })
}

/// Converts a compiled `ExecutionPlan` into `LEVEL 6` dry-run steps exhaustively (`AUD-003`).
///
/// Pure and testable without USB hardware:
/// - Timed `PAUSE <secs > 0>` -> `LiveDryRunStep::Dwell`
/// - Indefinite `PAUSE` / `PAUSE "message"` / `PAUSE 0` -> `LiveDryRunStep::OperatorPause`
/// - All spindle & digital output intents -> `LiveDryRunStep::InhibitedOutput` (`OUT == 0x00`)
/// - Exhaustive match on `ExecutionEventKind` (no silent `_ => {}` wildcard!).
#[must_use]
pub fn compile_plan_to_dry_run_steps(
    plan: &ExecutionPlan,
    origin: Point3Mm,
    start_work: Point3Mm,
    max_xy_mm_s: f64,
    max_z_mm_s: f64,
) -> Vec<LiveDryRunStep> {
    compile_plan_slice_to_dry_run_steps(plan, 0, origin, start_work, max_xy_mm_s, max_z_mm_s)
}

#[must_use]
pub fn compile_plan_slice_to_dry_run_steps(
    plan: &ExecutionPlan,
    start_event_index: usize,
    origin: Point3Mm,
    start_work: Point3Mm,
    max_xy_mm_s: f64,
    max_z_mm_s: f64,
) -> Vec<LiveDryRunStep> {
    compile_plan_slice_to_steps_with_spindle(
        plan,
        start_event_index,
        origin,
        start_work,
        max_xy_mm_s,
        max_z_mm_s,
        false,
    )
}

#[must_use]
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::too_many_lines
)]
pub fn compile_plan_slice_to_steps_with_spindle(
    plan: &ExecutionPlan,
    start_event_index: usize,
    origin: Point3Mm,
    start_work: Point3Mm,
    max_xy_mm_s: f64,
    max_z_mm_s: f64,
    allow_spindle_outputs: bool,
) -> Vec<LiveDryRunStep> {
    let clamp_speed = |val: f64, floor: f64, ceil: f64| {
        let hi = ceil.max(0.5);
        let lo = floor.min(hi);
        val.clamp(lo, hi)
    };
    let mut steps = Vec::with_capacity(plan.events.len().saturating_sub(start_event_index));
    let mut modal_move_xy_s = clamp_speed(25.0, 3.5, max_xy_mm_s);
    let mut modal_move_z_s = clamp_speed(10.0, 3.5, max_z_mm_s);
    let mut modal_jog_xy_s = clamp_speed(45.0, 5.0, max_xy_mm_s);
    let mut modal_jog_z_s = clamp_speed(18.0, 5.0, max_z_mm_s);
    let mut last_work = start_work;

    for (event_index, ev) in plan.events.iter().enumerate() {
        // Replay modal speed commands prior to `start_event_index` without emitting motion or hooks.
        if event_index < start_event_index {
            if let ExecutionEventKind::SetSpeeds {
                move_xy_mm_min,
                move_z_mm_min,
                jog_xy_mm_min,
                jog_z_mm_min,
            } = &ev.kind
            {
                if let Some(v) = move_xy_mm_min {
                    modal_move_xy_s = clamp_speed(v / 60.0, 3.5, max_xy_mm_s);
                }
                if let Some(v) = move_z_mm_min {
                    modal_move_z_s = clamp_speed(v / 60.0, 3.5, max_z_mm_s);
                }
                if let Some(v) = jog_xy_mm_min {
                    modal_jog_xy_s = clamp_speed(v / 60.0, 5.0, max_xy_mm_s);
                }
                if let Some(v) = jog_z_mm_min {
                    modal_jog_z_s = clamp_speed(v / 60.0, 5.0, max_z_mm_s);
                }
            }
            continue;
        }
        match &ev.kind {
            ExecutionEventKind::SetSpeeds {
                move_xy_mm_min,
                move_z_mm_min,
                jog_xy_mm_min,
                jog_z_mm_min,
            } => {
                if let Some(v) = move_xy_mm_min {
                    modal_move_xy_s = clamp_speed(v / 60.0, 3.5, max_xy_mm_s);
                }
                if let Some(v) = move_z_mm_min {
                    modal_move_z_s = clamp_speed(v / 60.0, 3.5, max_z_mm_s);
                }
                if let Some(v) = jog_xy_mm_min {
                    modal_jog_xy_s = clamp_speed(v / 60.0, 5.0, max_xy_mm_s);
                }
                if let Some(v) = jog_z_mm_min {
                    modal_jog_z_s = clamp_speed(v / 60.0, 5.0, max_z_mm_s);
                }
            }
            ExecutionEventKind::LinearMove {
                target_mm,
                feed_xy_mm_min,
                feed_z_mm_min,
            } => {
                let only_z = (target_mm.x - last_work.x).abs() < 1e-4
                    && (target_mm.y - last_work.y).abs() < 1e-4;
                let feed = if only_z {
                    feed_z_mm_min.map_or(modal_move_z_s, |v| clamp_speed(v / 60.0, 3.5, max_z_mm_s))
                } else {
                    feed_xy_mm_min
                        .map_or(modal_move_xy_s, |v| clamp_speed(v / 60.0, 3.5, max_xy_mm_s))
                };
                let mx = origin.x + target_mm.x;
                let my = origin.y + target_mm.y;
                let mz = origin.z + target_mm.z;
                steps.push(LiveDryRunStep::Linear {
                    event_index,
                    source_line: ev.span.line,
                    target_steps: [
                        (mx * STEPS_PER_MM_XY).round() as i32,
                        (my * STEPS_PER_MM_XY).round() as i32,
                        (mz * STEPS_PER_MM_Z).round() as i32,
                    ],
                    feed_mm_s: feed,
                    is_rapid: false,
                });
                last_work = *target_mm;
            }
            ExecutionEventKind::RapidMove {
                target_mm,
                jog_xy_mm_min,
                jog_z_mm_min,
            } => {
                let only_z = (target_mm.x - last_work.x).abs() < 1e-4
                    && (target_mm.y - last_work.y).abs() < 1e-4;
                let feed = if only_z {
                    jog_z_mm_min.map_or(modal_jog_z_s, |v| clamp_speed(v / 60.0, 5.0, max_z_mm_s))
                } else {
                    jog_xy_mm_min
                        .map_or(modal_jog_xy_s, |v| clamp_speed(v / 60.0, 5.0, max_xy_mm_s))
                };
                let mx = origin.x + target_mm.x;
                let my = origin.y + target_mm.y;
                let mz = origin.z + target_mm.z;
                steps.push(LiveDryRunStep::Linear {
                    event_index,
                    source_line: ev.span.line,
                    target_steps: [
                        (mx * STEPS_PER_MM_XY).round() as i32,
                        (my * STEPS_PER_MM_XY).round() as i32,
                        (mz * STEPS_PER_MM_Z).round() as i32,
                    ],
                    feed_mm_s: feed,
                    is_rapid: true,
                });
                last_work = *target_mm;
            }
            ExecutionEventKind::ArcMove {
                target_mm,
                center_offset_xy_mm,
                clockwise,
                feed_xy_mm_min,
            } => {
                let feed = feed_xy_mm_min
                    .map_or(modal_move_xy_s, |v| clamp_speed(v / 60.0, 3.5, max_xy_mm_s));
                steps.push(LiveDryRunStep::Arc {
                    event_index,
                    source_line: ev.span.line,
                    target_machine_mm: Point3Mm {
                        x: origin.x + target_mm.x,
                        y: origin.y + target_mm.y,
                        z: origin.z + target_mm.z,
                    },
                    center_offset_xy_mm: *center_offset_xy_mm,
                    clockwise: *clockwise,
                    feed_mm_s: feed,
                });
                last_work = *target_mm;
            }
            ExecutionEventKind::ProgrammedPause {
                duration_seconds: Some(secs),
                ..
            } if *secs > 0.0 => {
                steps.push(LiveDryRunStep::Dwell {
                    event_index,
                    source_line: ev.span.line,
                    duration_s: *secs,
                });
            }
            ExecutionEventKind::ProgrammedPause { message, .. } => {
                steps.push(LiveDryRunStep::OperatorPause {
                    event_index,
                    source_line: ev.span.line,
                    message: message.clone(),
                });
            }
            ExecutionEventKind::SpindleIntent(intent) => {
                if allow_spindle_outputs {
                    match intent {
                        SpindleIntent::Start => steps.push(LiveDryRunStep::SpindleStart {
                            event_index,
                            source_line: ev.span.line,
                        }),
                        SpindleIntent::Stop => steps.push(LiveDryRunStep::SpindleStop {
                            event_index,
                            source_line: ev.span.line,
                        }),
                        SpindleIntent::SetSpeed { rpm } => {
                            let rounded = rpm.clamp(0.0, f64::from(u16::MAX)).round() as u16;
                            steps.push(LiveDryRunStep::SpindleSetSpeed {
                                event_index,
                                source_line: ev.span.line,
                                rpm: rounded,
                            });
                        }
                    }
                } else {
                    let label = match intent {
                        SpindleIntent::Start => "Broche ON (C6/OUT1)".to_owned(),
                        SpindleIntent::Stop => "Broche OFF (C7)".to_owned(),
                        SpindleIntent::SetSpeed { rpm } => {
                            format!("Consigne broche {rpm:.0} tr/min")
                        }
                    };
                    steps.push(LiveDryRunStep::InhibitedOutput {
                        event_index,
                        source_line: ev.span.line,
                        label,
                    });
                }
            }
            ExecutionEventKind::OutputIntent { output, active } => {
                steps.push(LiveDryRunStep::InhibitedOutput {
                    event_index,
                    source_line: ev.span.line,
                    label: format!("Sortie OUT{output} {}", if *active { "ON" } else { "OFF" }),
                });
            }
            ExecutionEventKind::SetUnit { .. }
            | ExecutionEventKind::AssertUnit { .. }
            | ExecutionEventKind::SetDistanceMode { .. }
            | ExecutionEventKind::SetVariable { .. }
            | ExecutionEventKind::SetMetadata { .. }
            | ExecutionEventKind::SetupHookIntent { .. }
            | ExecutionEventKind::ProgramEnd => {}
        }
    }
    steps
}

/// Returns `true` when the live worker's job telemetry belongs to the currently loaded plan
/// (or when a job is actively `Running`/`Paused`, e.g. UI reconnecting mid-job) (`AUD-107`).
///
/// Prevents a newly loaded second file B from inheriting `Completed` / `100 %` from finished job A.
#[must_use]
pub fn live_job_matches_loaded_plan(
    phase: LiveJobPhase,
    job_plan_sha256: Option<&str>,
    loaded_plan_sha256: Option<&str>,
) -> bool {
    if matches!(phase, LiveJobPhase::Running | LiveJobPhase::Paused) {
        return true;
    }
    matches!(
        (job_plan_sha256, loaded_plan_sha256),
        (Some(job_hash), Some(loaded_hash)) if job_hash == loaded_hash
    )
}

/// Validates and clamps a requested live motion velocity against the profile ceiling
/// AND the V2xx 16-bit timer minimum (`3.5 mm/s`, `INT-AUDIT-02.3`).
///
/// Fails closed if `ceiling_mm_s < V2XX_MIN_ENCODABLE_SPEED_MM_S` so the encoder can NEVER
/// silently raise motion above the machine profile's configured speed ceiling.
pub fn checked_profile_speed(
    requested_mm_s: f64,
    floor_mm_s: f64,
    ceiling_mm_s: f64,
    context: &str,
) -> Result<f64, DaemonError> {
    if !ceiling_mm_s.is_finite() || ceiling_mm_s < V2XX_MIN_ENCODABLE_SPEED_MM_S {
        return Err(DaemonError::Ipc(format!(
            "plafond de vitesse profil incompatible ({context} : {ceiling_mm_s:.2} mm/s < minimum encodable V2xx {V2XX_MIN_ENCODABLE_SPEED_MM_S:.1} mm/s)"
        )));
    }
    let lo = floor_mm_s
        .clamp(V2XX_MIN_ENCODABLE_SPEED_MM_S, ceiling_mm_s)
        .min(ceiling_mm_s);
    Ok(requested_mm_s.clamp(lo, ceiling_mm_s))
}

/// Computes the safe continuous-jog Z travel budget (`mm`) honoring the spoilboard floor (`AUD-004`).
///
/// - Upward (`dir > 0`): remaining travel to `z_travel_mm` when Z is trusted, else `z_travel_mm`.
/// - Downward (`dir < 0`):
///   - When `z_trusted && z_surface == Some(ZReferenceSurface::Spoilboard)`: strictly capped at
///     remaining distance above `Z = 0.0 mm` (returns `0.0` at or below `0.05 mm` so descent is
///     blocked immediately, matching `check_soft_limits`).
///   - For `StockTop` or untrusted Z: full `z_travel_mm` (preserving negative cuts into stock).
#[must_use]
pub fn compute_continuous_z_budget_mm(
    dir: i8,
    cur_work_z_mm: f64,
    z_travel_mm: f64,
    z_trusted: bool,
    z_surface: Option<ZReferenceSurface>,
) -> f64 {
    if dir > 0 {
        if z_trusted {
            (z_travel_mm - cur_work_z_mm).max(0.0)
        } else {
            z_travel_mm
        }
    } else if z_trusted && z_surface == Some(ZReferenceSurface::Spoilboard) {
        if cur_work_z_mm <= 0.05 {
            0.0
        } else {
            cur_work_z_mm.min(z_travel_mm)
        }
    } else {
        z_travel_mm
    }
}
