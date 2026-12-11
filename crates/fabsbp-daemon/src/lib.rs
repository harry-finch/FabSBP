//! Isolated FabSBP machine daemon boundary, typed local IPC contract (`ADR-0001`),
//! strict preflight / soft limits, and deterministic `M8` execution engine.

pub mod engine;
#[cfg(unix)]
pub mod ipc_unix;
pub mod live_bridge;
pub mod preflight;
pub mod preview;
pub mod profile_store;
pub mod remote_web;
pub mod sim_bridge;
pub mod work_origins;
pub mod workflow;

use crate::engine::EngineTelemetry;
use crate::live_bridge::{
    evaluate_latest_interrupted_journal, InterruptedJournalAssessment, JournalProvenanceFilter,
    LiveManualBridge,
};
use crate::preflight::PreflightReport;
use crate::preview::JobPreviewDto;
use crate::profile_store::{
    lifecycle_stage_label, ProfileDocumentDto, ProfileSummaryDto, ProfileValidationDto,
    SaveProfileOutcome,
};
use crate::remote_web::{
    RemoteActiveController, RemoteDaemonTarget, RemoteMobileStateDto, RemoteSessionStatusDto,
    RemoteWebController,
};
use crate::sim_bridge::SimSession;
use crate::work_origins::{
    default_work_origins_path, WorkOriginPreset, WorkOriginProvenance, WorkOriginStore,
};
use crate::workflow::{WorkflowSequenceKind, WorkflowSnapshotDto};
use fabsbp_core::{
    ControllerState, ExecutionLifecycle, ExecutionState, HardwareAuthorityLevel, JobSetupState,
    MachineState, ProgramState, ZEstablishmentMethod, ZReferenceSurface,
};
use fabsbp_journal::RecoveryPlan;
use fabsbp_profile::{validate_profile, JobSetupOverride, JobSetupRequirements, MachineProfile};
use fabsbp_protocol::live_readonly::{list_shopbot_usb_devices, ShopBotUsbRole};
use fabsbp_protocol::{ControllerTransport, OfflineNullTransport};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use thiserror::Error;

/// Cache TTL for passive USB presence enumeration inside `DaemonSnapshot` (`1 Hz` instead of `12.5 Hz`).
const USB_PRESENCE_CACHE_TTL: Duration = Duration::from_secs(1);

/// Current version of the local NDJSON IPC contract (`ADR-0001`).
///
/// Bumped to `v2` in `INT-AUDIT-02.4` following the `DaemonSnapshot` schema evolution
/// (`position_provenance`, `active_profile_is_fallback`, private `JogLeaseStarted`).
pub const IPC_PROTOCOL_VERSION: u32 = 2;

/// Errors returned by daemon request handling.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum DaemonError {
    #[error(
        "version de protocole IPC non prise en charge : reçue {received}, attendue {expected}"
    )]
    UnsupportedProtocolVersion { received: u32, expected: u32 },
    #[error("action refusée au niveau d'autorité matérielle {active:?}")]
    AuthorityDenied { active: HardwareAuthorityLevel },
    #[error("erreur canal IPC local : {0}")]
    Ipc(String),
}

/// Passive diagnostic observations for the Expert V2xx inspector (`R-028`).
///
/// Strictly built from already-collected frames — NEVER triggers any extra USB read/write,
/// and NEVER fabricates values when unavailable (`None` in simulation or before observation).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct V2xxDiagnosticSnapshotDto {
    pub source_mode: String,
    pub st50_raw_hex: Option<String>,
    pub st50_observed_epoch_ms: Option<u64>,
    pub st50_firmware_version: Option<u8>,
    pub st50_inputs_low: Option<u8>,
    pub st50_inputs_high: Option<u8>,
    pub st50_outputs_low: Option<u8>,
    pub st50_axis_steps: Option<[i32; 3]>,
    pub st50_stream_summary: Option<[u8; 3]>,
    pub st50_analog_raw: Option<[u16; 2]>,
    pub st50_total_steps_mod65536: Option<u16>,
    /// Readback RPM setpoint on `COM7` (`0x0023`) — NEVER presented as measured rotation!
    pub com7_rpm_setpoint: Option<u16>,
    pub com7_source: Option<String>,
    pub com7_observed_epoch_ms: Option<u64>,
    pub buffer_capacity_slots: u8,
    pub buffer_free_slots: Option<u8>,
    pub buffer_occupied_slots: Option<u8>,
    pub buffer_source: Option<String>,
    pub buffer_observed_epoch_ms: Option<u64>,
    pub blocks_buffered_total: u64,
    pub blocks_confirmed_total: u64,
}

/// Complete, read-only state snapshot emitted by `fabsbp-daemon` to clients.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DaemonSnapshot {
    pub protocol_version: u32,
    pub daemon_pid: u32,
    pub uptime_ms: u64,
    pub authority: HardwareAuthorityLevel,
    pub transport_name: String,
    pub live_mode: bool,
    pub live_dry_run_unlocked: bool,
    /// Explicitly `false` by default; `true` ONLY when `LEVEL 7 — SPINDLE & OUTPUTS` (`M15`) is unlocked.
    #[serde(default)]
    pub live_spindle_unlocked: bool,
    /// Honest confirmation truth of digital output disarm (`confirmed_off`, `active`, `disarming`, `unconfirmed_unknown`, `AUD-001`, `AUD-003`).
    #[serde(default)]
    pub live_outputs_disarm_state: fabsbp_protocol::live_manual::OutputsDisarmState,
    pub live_inhibited_outputs: u64,
    pub position_provenance: fabsbp_protocol::live_manual::PositionProvenance,
    pub live_moving: bool,
    pub live_last_error: Option<String>,
    pub live_active_operation: Option<String>,
    pub live_plate_reminder: bool,
    pub live_homing_repeatability_mm: Option<[f64; 2]>,
    pub live_z_probe_repeatability_mm: Option<f64>,
    pub v2xx_usb_present: bool,
    pub spindle_usb_present: bool,
    pub blur_stop_count: u64,
    pub heartbeat_count: u64,
    pub dust_active: bool,
    pub completed_event_index: usize,
    pub has_job_preview: bool,
    pub preview_revision: u64,
    pub active_profile_id: String,
    pub active_profile_name: String,
    pub active_profile_revision: u32,
    pub active_profile_lifecycle: String,
    pub active_profile_placeholder_count: usize,
    pub active_profile_is_fallback: bool,
    pub active_job_override: Option<JobSetupOverride>,
    pub resolved_requirements: JobSetupRequirements,
    pub workflow: WorkflowSnapshotDto,
    pub program_state: ProgramState,
    pub controller_state: ControllerState,
    pub machine_state: MachineState,
    pub job_setup_state: JobSetupState,
    pub execution_state: ExecutionState,
    pub engine_telemetry: Option<EngineTelemetry>,
    pub preflight: Option<PreflightReport>,
    pub recovery_plan: Option<RecoveryPlan>,
    /// Explicit refusal reason when an interrupted durable journal fails identity verification (`M14`).
    #[serde(default)]
    pub recovery_refusal_reason: Option<String>,
    /// File name of the inspected interrupted durable journal, when present (`M14`).
    #[serde(default)]
    pub recovery_journal_file: Option<String>,
    /// Saved absolute-machine XY work origin presets (`R-029`).
    #[serde(default)]
    pub work_origin_presets: Vec<WorkOriginPreset>,
    /// Explicit error surfaced when `work-origins.json` on disk is unreadable or corrupt (`AUD-009`).
    #[serde(default)]
    pub work_origin_store_error: Option<String>,
    /// Passive V2xx/COM7/buffer observations for Expert diagnostics (`R-028`, zero extra USB I/O).
    #[serde(default)]
    pub v2xx_diagnostics: V2xxDiagnosticSnapshotDto,
    /// Public status of the optional Wi-Fi mobile remote session (`R-031`, contains ZERO secrets).
    #[serde(default)]
    pub remote_control: RemoteSessionStatusDto,
}

/// Versioned request envelope sent by CLI or UI clients over local IPC.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DaemonRequestEnvelope {
    pub protocol_version: u32,
    pub request_id: u64,
    pub payload: DaemonRequest,
}

/// Typed client requests supported by the daemon boundary.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum DaemonRequest {
    Ping,
    GetSnapshot,
    GetJobPreview,
    ClientHeartbeat,
    WindowBlurStopJog,
    ShutdownIfIdle,
    LoadSbpFile {
        path: String,
    },
    SimHomeXy,
    SimSetWorkOrigin {
        x_mm: f64,
        y_mm: f64,
    },
    /// Sets strictly ONE horizontal work-origin axis (`"x"` or `"y"`), keeping the other axis's
    /// independent trust state unchanged (`AUD-103`).
    SimSetWorkOriginAxis {
        axis: String,
        position_mm: f64,
    },
    SimSetZReference {
        surface: ZReferenceSurface,
        method: ZEstablishmentMethod,
    },
    SimConfirmToolFixture,
    SimStartJob,
    SimStepBatch {
        max_events: usize,
    },
    SimRequestPause,
    SimManualJog {
        dx_mm: f64,
        dy_mm: f64,
        dz_mm: f64,
        #[serde(default)]
        speed_mm_s: Option<f64>,
    },
    SimGoTo {
        x_mm: f64,
        y_mm: f64,
        z_mm: f64,
        safe_z_first: bool,
        #[serde(default)]
        speed_mm_s: Option<f64>,
    },
    LiveConnectManual,
    LiveDisconnect,
    LiveSetDryRunUnlocked {
        unlocked: bool,
    },
    /// Explicitly unlocks or re-locks `LEVEL 7 — SPINDLE & OUTPUTS` (`M15` / `R-019`).
    LiveSetSpindleUnlocked {
        unlocked: bool,
        #[serde(default)]
        qualification_confirmed: bool,
    },
    /// Turns the real HSD spindle ON (requires `LEVEL 7` + `COM7` RPM confirmation) or OFF (`0x00`, always allowed).
    LiveSetSpindle {
        active: bool,
        #[serde(default)]
        rpm: Option<u16>,
    },
    /// Updates the live spindle RPM on `COM7` with mandatory `0x0023` readback (`LEVEL 7`).
    LiveSetSpindleRpm {
        rpm: u16,
    },
    LiveStartContinuousJog {
        axis: String,
        dir: i8,
        #[serde(default)]
        speed_mm_s: Option<f64>,
    },
    LiveRenewContinuousJog {
        lease_id: u64,
    },
    LiveStopMotion,
    SimPrepareReentry,
    SimResumeJob,
    SimAbortJob,
    SimSetFeedOverride {
        pct: u16,
    },
    SimSetContourConfig {
        mode: String,
        #[serde(default)]
        max_deviation_mm: Option<f64>,
        #[serde(default)]
        arc_chord_tolerance_mm: Option<f64>,
    },
    SimToggleDust {
        active: bool,
    },
    SimInjectFault {
        fault: String,
    },
    SimResetFault,
    ListProfiles,
    GetActiveProfile,
    LoadProfile {
        path: String,
    },
    SelectProfile {
        path: String,
    },
    ValidateProfile {
        profile: Box<MachineProfile>,
    },
    SaveProfile {
        profile: Box<MachineProfile>,
        create_new: bool,
        activate: bool,
    },
    SetJobOverride {
        job_override: Option<JobSetupOverride>,
    },
    RunWorkflowStep {
        sequence: WorkflowSequenceKind,
        step_index: usize,
    },
    RunPostJobSequence,
    TriggerToolChange,
    SimGoToToolChange,
    /// Re-evaluates the latest interrupted durable journal against the loaded `.sbp`, profile, and contour (`M14`).
    InspectInterruptedJournal,
    /// Explicitly dismisses the currently surfaced interrupted/refused durable journal (`M14`).
    DismissInterruptedJournal,
    /// Starts a `LEVEL 6` guided recovery dry-run job from the verified `RecoveryPlan` (`M14`).
    LiveStartGuidedRecovery {
        operator_checks_confirmed: bool,
    },
    /// Saves the current trusted absolute-machine XY work origin as a named/per-file preset (`R-029`).
    SaveWorkOriginPreset {
        name: String,
        #[serde(default)]
        source_file: Option<String>,
        #[serde(default)]
        note: Option<String>,
    },
    /// Explicitly restores a saved XY work-origin preset (requires XY homed; never alters Z0, `R-029`).
    ///
    /// Restoring a `legacy_unverified` preset or a preset from another machine profile requires
    /// `confirm_unverified_or_other_profile == true` (`Action 9`).
    ApplyWorkOriginPreset {
        id: String,
        #[serde(default)]
        confirm_unverified_or_other_profile: bool,
    },
    /// Deletes a saved XY work-origin preset by ID (`R-029`).
    DeleteWorkOriginPreset {
        id: String,
    },
    /// Opens an encrypted, password-protected local Wi-Fi remote session (`R-031`).
    RemoteStartSession {
        #[serde(default = "default_remote_ttl_secs")]
        ttl_secs: u64,
        #[serde(default = "default_remote_locale")]
        locale: String,
        #[serde(default = "default_remote_units")]
        display_units: String,
        #[serde(default)]
        bind_loopback_only: bool,
        #[serde(default)]
        bind_address: Option<std::net::Ipv4Addr>,
    },
    /// Closes the active Wi-Fi remote session and invalidates all credentials (`R-031`).
    RemoteStopSession,
    RemoteListAddresses,
    /// Immediately revokes the connected mobile device and restores desktop control (`R-031`).
    RemoteRevokeClient,
    /// Exports the public Workshop Root CA certificate PEM + SHA-256 fingerprint (`R-031`).
    RemoteExportCaCert,
    /// Synchronizes active desktop locale and display units to an open mobile remote session (`R-031`).
    RemoteUpdatePreferences {
        locale: String,
        display_units: String,
    },
}

fn default_remote_ttl_secs() -> u64 {
    1800
}

fn default_remote_locale() -> String {
    "fr".to_owned()
}

fn default_remote_units() -> String {
    "mm".to_owned()
}

/// Typed responses returned by the daemon over local IPC.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "data", rename_all = "snake_case")]
pub enum DaemonResponse {
    Pong {
        protocol_version: u32,
        daemon_pid: u32,
        authority: HardwareAuthorityLevel,
    },
    Snapshot(Box<DaemonSnapshot>),
    /// Returned exclusively to the client that started a continuous jog (`INT-AUDIT-02.3`).
    JogLeaseStarted {
        lease_id: u64,
        snapshot: Box<DaemonSnapshot>,
    },
    JobPreview(Box<Option<JobPreviewDto>>),
    JobLoaded {
        snapshot: Box<DaemonSnapshot>,
        preview: Box<JobPreviewDto>,
    },
    ProfileList(Vec<ProfileSummaryDto>),
    ProfileDocument(Box<ProfileDocumentDto>),
    ProfileValidation(ProfileValidationDto),
    ProfileSelected {
        snapshot: Box<DaemonSnapshot>,
        document: Box<ProfileDocumentDto>,
    },
    ProfileSaved {
        snapshot: Box<DaemonSnapshot>,
        document: Box<ProfileDocumentDto>,
        list: Vec<ProfileSummaryDto>,
    },
    ProfileValidationError {
        validation: ProfileValidationDto,
        message: String,
    },
    HeartbeatAck,
    JogStoppedOnBlur {
        blur_stop_count: u64,
    },
    ShutdownAck {
        accepted: bool,
    },
    /// Returned exclusively on the local `0600` desktop socket when starting `R-031`
    /// (`one_time_password` NEVER enters `DaemonSnapshot`, URLs, logs, or exports).
    RemoteAddresses {
        addresses: Vec<std::net::Ipv4Addr>,
    },
    RemoteSessionStarted {
        status: RemoteSessionStatusDto,
        one_time_password: String,
        snapshot: Box<DaemonSnapshot>,
    },
    /// Public PEM & SHA-256 fingerprint of the Workshop Root CA for browser verification (`R-031`).
    RemoteCaCertificate {
        pem: String,
        fingerprint_sha256: String,
    },
    Error {
        code: String,
        message: String,
    },
}

/// In-memory isolated daemon core holding the five state domains and offline `M8` simulator.
pub struct MachineDaemon<T: ControllerTransport = OfflineNullTransport> {
    started_at: Instant,
    authority: HardwareAuthorityLevel,
    transport: T,
    blur_stop_count: u64,
    heartbeat_count: u64,
    sim: SimSession,
    live: Option<LiveManualBridge>,
    /// Lock-free stop registry shared with the IPC server so `Stop` never waits behind a slow import (`INT-AUDIT-02.4`).
    live_stop_registry: Arc<Mutex<Option<fabsbp_protocol::live_manual::LiveStopHandle>>>,
    usb_presence_cache: Mutex<Option<(Instant, bool, bool)>>,
    profile_placeholder_cache: Mutex<Option<(String, u32, usize)>>,
    /// Latest interrupted durable journal assessment (`M14` scenarios 4 & 5).
    interrupted_recovery: Option<InterruptedJournalAssessment>,
    /// Journals explicitly dismissed by the operator during this daemon session.
    dismissed_recovery_journals: Vec<PathBuf>,
    /// Durable store of named / per-file XY work-origin presets (`R-029`).
    work_origins: WorkOriginStore,
    /// Sticky latch preserving `UnconfirmedUnknown` after disconnect if final output disarm failed (`Point 4`).
    latched_outputs_disarm_state: fabsbp_protocol::live_manual::OutputsDisarmState,
    latched_outputs_disarm_error: Option<String>,
    /// Optional on-demand encrypted Wi-Fi remote-control session (`R-031`, closed by default).
    remote: RemoteWebController,
}

impl Default for MachineDaemon<OfflineNullTransport> {
    fn default() -> Self {
        Self::new_offline()
    }
}

impl MachineDaemon<OfflineNullTransport> {
    /// Creates a strictly offline (`LEVEL 0`) daemon instance.
    pub fn new_offline() -> Self {
        Self::with_transport(
            HardwareAuthorityLevel::Level0OfflineOnly,
            OfflineNullTransport,
        )
    }

    /// Creates a strictly offline (`LEVEL 0`) daemon anchored to a custom profiles directory.
    pub fn new_offline_with_profiles_dir(profiles_dir: PathBuf) -> Self {
        Self {
            started_at: Instant::now(),
            authority: HardwareAuthorityLevel::Level0OfflineOnly,
            transport: OfflineNullTransport,
            blur_stop_count: 0,
            heartbeat_count: 0,
            sim: SimSession::with_profiles_dir(profiles_dir),
            live: None,
            live_stop_registry: Arc::new(Mutex::new(None)),
            usb_presence_cache: Mutex::new(None),
            profile_placeholder_cache: Mutex::new(None),
            interrupted_recovery: None,
            dismissed_recovery_journals: Vec::new(),
            work_origins: WorkOriginStore::open(default_work_origins_path()),
            latched_outputs_disarm_state:
                fabsbp_protocol::live_manual::OutputsDisarmState::ConfirmedOff,
            latched_outputs_disarm_error: None,
            remote: RemoteWebController::default(),
        }
    }
}

impl<T: ControllerTransport> MachineDaemon<T> {
    /// Creates a daemon whose authority is capped by the transport's maximum authority.
    pub fn with_transport(requested_authority: HardwareAuthorityLevel, transport: T) -> Self {
        let capped = requested_authority.min(transport.max_authority());
        Self {
            started_at: Instant::now(),
            authority: capped,
            transport,
            blur_stop_count: 0,
            heartbeat_count: 0,
            sim: SimSession::new(),
            live: None,
            live_stop_registry: Arc::new(Mutex::new(None)),
            usb_presence_cache: Mutex::new(None),
            profile_placeholder_cache: Mutex::new(None),
            interrupted_recovery: None,
            dismissed_recovery_journals: Vec::new(),
            work_origins: WorkOriginStore::open(default_work_origins_path()),
            latched_outputs_disarm_state:
                fabsbp_protocol::live_manual::OutputsDisarmState::ConfirmedOff,
            latched_outputs_disarm_error: None,
            remote: RemoteWebController::default(),
        }
    }

    /// Wraps this daemon in `Arc<Mutex<Self>>` and binds the weak self-reference required by
    /// the on-demand `R-031` HTTPS remote server.
    pub fn into_shared(self) -> Arc<Mutex<Self>>
    where
        T: Send + 'static,
    {
        let shared = Arc::new(Mutex::new(self));
        let weak: std::sync::Weak<Mutex<dyn RemoteDaemonTarget>> = Arc::downgrade(&shared) as _;
        if let Ok(mut guard) = shared.lock() {
            guard.bind_remote_self(weak);
        }
        shared
    }

    /// Binds the weak shared reference used by the on-demand `R-031` HTTPS listener.
    pub fn bind_remote_self(&mut self, weak: std::sync::Weak<Mutex<dyn RemoteDaemonTarget>>) {
        self.remote.bind_daemon(weak, self.live_stop_registry());
    }

    /// Overrides the directory storing the `R-031` Workshop Root CA (for isolated tests).
    pub fn set_remote_tls_dir(&mut self, dir: PathBuf) {
        self.remote.set_tls_dir(dir);
    }

    /// Attaches a pre-built [`LiveManualBridge`] (used for end-to-end daemon tests on fake transports).
    pub fn attach_live_bridge(&mut self, bridge: LiveManualBridge) {
        if bridge.telemetry().outputs_confirmed_off() {
            self.latched_outputs_disarm_state =
                fabsbp_protocol::live_manual::OutputsDisarmState::ConfirmedOff;
            self.latched_outputs_disarm_error = None;
        }
        if let Ok(mut reg) = self.live_stop_registry.lock() {
            *reg = Some(bridge.stop_handle());
        }
        self.live = Some(bridge);
    }

    /// Overrides the journals directory used by offline simulation & `M14` recovery inspection (for isolated tests).
    pub fn set_journals_dir(&mut self, dir: PathBuf) {
        self.sim.journals_dir = dir;
    }

    /// Overrides the durable work-origin presets file path (for isolated tests).
    pub fn set_work_origins_path(&mut self, path: PathBuf) {
        self.work_origins = WorkOriginStore::open(path);
    }

    /// Re-evaluates the latest interrupted durable journal against the currently loaded plan,
    /// profile, contour configuration, and reconciled physical machine state (`M14`).
    pub fn refresh_interrupted_recovery(&mut self) {
        if self.has_active_job() {
            self.interrupted_recovery = None;
            return;
        }
        let Some(plan) = self.sim.engine.plan() else {
            self.interrupted_recovery = None;
            return;
        };
        let profile = self.sim.engine.profile();
        let (journals_dir, machine_state, failure_class, provenance_filter) =
            if let Some(ref live) = self.live {
                (
                    live.journals_dir(),
                    live.current_machine_state(),
                    fabsbp_journal::FailureClass::HostUsbDisconnect,
                    JournalProvenanceFilter::LiveHardwareOnly,
                )
            } else {
                (
                    self.sim.journals_dir.clone(),
                    self.sim.telemetry().machine_state,
                    fabsbp_journal::FailureClass::HostUsbDisconnect,
                    JournalProvenanceFilter::SimulationOnly,
                )
            };
        self.interrupted_recovery = evaluate_latest_interrupted_journal(
            &journals_dir,
            plan,
            profile,
            self.sim.contour_config,
            &machine_state,
            failure_class,
            &self.dismissed_recovery_journals,
            provenance_filter,
        );
    }

    /// Returns the shared immediate-stop registry for the IPC server fast-path.
    #[must_use]
    pub fn live_stop_registry(
        &self,
    ) -> Arc<Mutex<Option<fabsbp_protocol::live_manual::LiveStopHandle>>> {
        Arc::clone(&self.live_stop_registry)
    }

    /// Returns the currently granted hardware authority level.
    pub fn authority(&self) -> HardwareAuthorityLevel {
        if let Some(ref live) = self.live {
            live.authority()
        } else {
            self.authority
        }
    }

    /// Returns `true` when any live or simulated job is actively running or paused (`AUD-009`).
    #[must_use]
    pub fn has_active_job(&self) -> bool {
        if self
            .live
            .as_ref()
            .is_some_and(LiveManualBridge::has_active_job)
        {
            return true;
        }
        matches!(
            self.sim.engine.telemetry().lifecycle,
            ExecutionLifecycle::Running
                | ExecutionLifecycle::PauseRequested
                | ExecutionLifecycle::PauseConfirmed
                | ExecutionLifecycle::ManualIntervention
                | ExecutionLifecycle::ResumePreparation
        )
    }

    /// Returns `true` when no job (admitted, running, or paused) or live manual move is active.
    pub fn is_idle_for_shutdown(&self) -> bool {
        if self.has_active_job() {
            return false;
        }
        if self
            .live
            .as_ref()
            .is_some_and(LiveManualBridge::is_busy_for_shutdown)
        {
            return false;
        }
        true
    }

    fn cached_usb_presence(&self) -> (bool, bool) {
        if let Ok(guard) = self.usb_presence_cache.lock() {
            if let Some((captured_at, v2xx, spindle)) = *guard {
                if captured_at.elapsed() < USB_PRESENCE_CACHE_TTL {
                    return (v2xx, spindle);
                }
            }
        }
        let pair = list_shopbot_usb_devices()
            .map(|devs| {
                let v2xx = devs
                    .iter()
                    .any(|d| d.role == ShopBotUsbRole::V2xxController);
                let spindle = devs
                    .iter()
                    .any(|d| d.role == ShopBotUsbRole::SpindleControl);
                (v2xx, spindle)
            })
            .unwrap_or((false, false));
        if let Ok(mut guard) = self.usb_presence_cache.lock() {
            *guard = Some((Instant::now(), pair.0, pair.1));
        }
        pair
    }

    fn cached_profile_placeholder_count(&self, profile: &MachineProfile) -> usize {
        if let Ok(guard) = self.profile_placeholder_cache.lock() {
            if let Some((ref id, rev, count)) = *guard {
                if *id == profile.id && rev == profile.revision {
                    return count;
                }
            }
        }
        let count = validate_profile(profile).placeholder_fields.len();
        if let Ok(mut guard) = self.profile_placeholder_cache.lock() {
            *guard = Some((profile.id.clone(), profile.revision, count));
        }
        count
    }

    /// Builds a consistent snapshot of all five separated state domains.
    ///
    /// Performs only passive `LEVEL 0` USB presence enumeration (cached at 1 Hz; never opens
    /// any device and never blocks or fails when the ShopBot is powered off or unplugged).
    pub fn snapshot(&self) -> DaemonSnapshot {
        self.snapshot_with_remote(self.remote.status())
    }

    fn snapshot_with_remote(&self, remote_control: RemoteSessionStatusDto) -> DaemonSnapshot {
        let (v2xx_usb_present, spindle_usb_present) = self.cached_usb_presence();

        let uptime_ms = u64::try_from(self.started_at.elapsed().as_millis()).unwrap_or(u64::MAX);
        let tel = self.sim.telemetry();
        let active_profile = self.sim.engine.profile();
        let active_profile_placeholder_count =
            self.cached_profile_placeholder_count(active_profile);
        let sim_buf =
            u8::try_from(tel.controller_state.buffer_depth.unwrap_or(0).min(8)).unwrap_or(0);
        let sim_diagnostics = V2xxDiagnosticSnapshotDto {
            source_mode: "simulated".to_owned(),
            buffer_capacity_slots: 8,
            buffer_free_slots: Some(8_u8.saturating_sub(sim_buf)),
            buffer_occupied_slots: Some(sim_buf),
            buffer_source: Some("simulated_controller".to_owned()),
            buffer_observed_epoch_ms: Some(
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX)),
            ),
            blocks_buffered_total: tel.blocks_buffered_total,
            blocks_confirmed_total: tel.blocks_confirmed_total,
            ..V2xxDiagnosticSnapshotDto::default()
        };
        let mut snap = DaemonSnapshot {
            protocol_version: IPC_PROTOCOL_VERSION,
            daemon_pid: std::process::id(),
            uptime_ms,
            authority: self.authority,
            transport_name: self.transport.transport_name().to_string(),
            live_mode: false,
            live_dry_run_unlocked: false,
            live_spindle_unlocked: false,
            live_outputs_disarm_state: self.latched_outputs_disarm_state,
            live_inhibited_outputs: 0,
            position_provenance: fabsbp_protocol::live_manual::PositionProvenance::Simulated,
            live_moving: self.sim.has_active_async_motion(),
            live_last_error: self.latched_outputs_disarm_error.clone(),
            live_active_operation: None,
            live_plate_reminder: false,
            live_homing_repeatability_mm: None,
            live_z_probe_repeatability_mm: None,
            v2xx_usb_present,
            spindle_usb_present,
            blur_stop_count: self.blur_stop_count,
            heartbeat_count: self.heartbeat_count,
            dust_active: self.sim.dust_active,
            completed_event_index: self.sim.engine.completed_event_index(),
            has_job_preview: self.sim.preview.is_some(),
            preview_revision: self.sim.preview_revision,
            active_profile_id: active_profile.id.clone(),
            active_profile_name: active_profile.name.clone(),
            active_profile_revision: active_profile.revision,
            active_profile_lifecycle: lifecycle_stage_label(&active_profile.lifecycle).to_owned(),
            active_profile_placeholder_count,
            active_profile_is_fallback: self.sim.profile_is_fallback,
            active_job_override: self.sim.active_job_override.clone(),
            resolved_requirements: self.sim.resolved_requirements(),
            workflow: self.sim.workflow_snapshot(),
            program_state: tel.program_state.clone(),
            controller_state: tel.controller_state.clone(),
            machine_state: tel.machine_state.clone(),
            job_setup_state: tel.job_setup_state.clone(),
            execution_state: tel.execution_state.clone(),
            engine_telemetry: Some(tel),
            preflight: self.sim.last_preflight.clone(),
            recovery_plan: self.sim.last_recovery_plan.clone(),
            recovery_refusal_reason: None,
            recovery_journal_file: None,
            work_origin_presets: self.work_origins.presets().to_vec(),
            work_origin_store_error: self.work_origins.load_error().map(ToOwned::to_owned),
            v2xx_diagnostics: sim_diagnostics,
            remote_control,
        };
        if let Some(ref live) = self.live {
            live.overlay_snapshot(
                &mut snap,
                self.sim.engine.timeline(),
                self.sim.engine.plan().map(|p| p.plan_sha256.as_str()),
            );
        }
        if snap.recovery_plan.is_none() && !self.has_active_job() {
            if let Some(ref assessment) = self.interrupted_recovery {
                snap.recovery_plan.clone_from(&assessment.plan);
                snap.recovery_refusal_reason
                    .clone_from(&assessment.refusal_reason);
                snap.recovery_journal_file = Some(assessment.journal_file_name.clone());
            }
        }
        snap
    }

    /// Handles a typed IPC request envelope deterministically.
    pub fn handle_request(
        &mut self,
        envelope: &DaemonRequestEnvelope,
    ) -> Result<DaemonResponse, DaemonError> {
        self.handle_request_with_stop_state(envelope, false)
    }

    /// Handles a typed IPC request envelope, knowing whether the IPC fast-path already fired
    /// the lock-free `LiveStopHandle` for this request so one click never fires twice (`AUD-101`).
    #[allow(clippy::too_many_lines)]
    pub fn handle_request_with_stop_state(
        &mut self,
        envelope: &DaemonRequestEnvelope,
        stop_already_triggered: bool,
    ) -> Result<DaemonResponse, DaemonError> {
        if envelope.protocol_version != IPC_PROTOCOL_VERSION {
            return Err(DaemonError::UnsupportedProtocolVersion {
                received: envelope.protocol_version,
                expected: IPC_PROTOCOL_VERSION,
            });
        }

        tracing::debug!(
            request_id = envelope.request_id,
            authority = self.authority.as_u8(),
            "handling daemon IPC request"
        );

        // Desktop commands that move, zero, pause, or stop always preempt active mobile motion (`R-031`).
        if matches!(
            envelope.payload,
            DaemonRequest::SimManualJog { .. }
                | DaemonRequest::SimGoTo { .. }
                | DaemonRequest::SimHomeXy
                | DaemonRequest::SimSetWorkOrigin { .. }
                | DaemonRequest::SimSetWorkOriginAxis { .. }
                | DaemonRequest::SimSetZReference { .. }
                | DaemonRequest::SimStartJob
                | DaemonRequest::SimRequestPause
                | DaemonRequest::SimAbortJob
                | DaemonRequest::SimPrepareReentry
                | DaemonRequest::SimResumeJob
                | DaemonRequest::LiveStartContinuousJog { .. }
                | DaemonRequest::LiveStopMotion
                | DaemonRequest::RunWorkflowStep { .. }
                | DaemonRequest::RunPostJobSequence
                | DaemonRequest::SimGoToToolChange
                | DaemonRequest::TriggerToolChange
                | DaemonRequest::ApplyWorkOriginPreset { .. }
                | DaemonRequest::LiveStartGuidedRecovery { .. }
                | DaemonRequest::LiveSetSpindle { .. }
                | DaemonRequest::SimToggleDust { .. }
                | DaemonRequest::LiveDisconnect
                | DaemonRequest::LiveConnectManual
                | DaemonRequest::LiveSetDryRunUnlocked { .. }
                | DaemonRequest::LiveSetSpindleUnlocked { .. }
        ) {
            if self.remote.job_stop_pending()
                && !matches!(
                    envelope.payload,
                    DaemonRequest::LiveStopMotion
                        | DaemonRequest::SimAbortJob
                        | DaemonRequest::SimRequestPause
                        | DaemonRequest::LiveDisconnect
                        | DaemonRequest::LiveSetSpindle { active: false, .. }
                        | DaemonRequest::SimToggleDust { active: false }
                        | DaemonRequest::LiveSetDryRunUnlocked { unlocked: false }
                        | DaemonRequest::LiveSetSpindleUnlocked {
                            unlocked: false,
                            ..
                        }
                )
            {
                return Err(DaemonError::Ipc("arrêt mobile en cours".into()));
            }
            if let Some(already) = self.remote.on_desktop_takeover() {
                let explicit_stop = matches!(
                    envelope.payload,
                    DaemonRequest::LiveStopMotion | DaemonRequest::SimAbortJob
                );
                if explicit_stop {
                    self.sim.stop_motion();
                } else {
                    self.stop_owned_motion(already || stop_already_triggered);
                }
            }
        }

        if !matches!(
            envelope.payload,
            DaemonRequest::RemoteStartSession { .. }
                | DaemonRequest::RemoteStopSession
                | DaemonRequest::RemoteRevokeClient
        ) {
            self.sim.advance_async_motion();
        }

        match &envelope.payload {
            DaemonRequest::Ping => Ok(DaemonResponse::Pong {
                protocol_version: IPC_PROTOCOL_VERSION,
                daemon_pid: std::process::id(),
                authority: self.authority,
            }),
            DaemonRequest::GetSnapshot => Ok(DaemonResponse::Snapshot(Box::new(self.snapshot()))),
            DaemonRequest::GetJobPreview => Ok(DaemonResponse::JobPreview(Box::new(
                self.sim.preview.clone(),
            ))),
            DaemonRequest::ClientHeartbeat => {
                self.heartbeat_count = self.heartbeat_count.saturating_add(1);
                Ok(DaemonResponse::HeartbeatAck)
            }
            DaemonRequest::WindowBlurStopJog => {
                self.blur_stop_count = self.blur_stop_count.saturating_add(1);
                if let Some(live) = self.live.as_ref().filter(|_| {
                    self.remote.status().active_controller == RemoteActiveController::Desktop
                }) {
                    live.stop_manual_jog_on_blur();
                }
                Ok(DaemonResponse::JogStoppedOnBlur {
                    blur_stop_count: self.blur_stop_count,
                })
            }
            DaemonRequest::LiveConnectManual => {
                if self.sim.profile_is_fallback {
                    return Err(DaemonError::Ipc(
                        "connexion matérielle V2xx refusée : aucun profil machine TOML valide chargé (profil de repli simulation actif — sélectionnez un profil atelier valide)"
                            .to_owned(),
                    ));
                }
                let report = validate_profile(self.sim.engine.profile());
                if !report.is_valid() {
                    let first = report
                        .errors
                        .first()
                        .map_or("erreur de validation profil", |e| e.message.as_str());
                    return Err(DaemonError::Ipc(format!(
                        "connexion matérielle V2xx refusée : profil machine invalide ({first})"
                    )));
                }
                if self.live.is_none() {
                    let bridge = LiveManualBridge::connect()?;
                    self.attach_live_bridge(bridge);
                }
                self.refresh_interrupted_recovery();
                Ok(DaemonResponse::Snapshot(Box::new(self.snapshot())))
            }
            DaemonRequest::LiveDisconnect => {
                if let Ok(mut reg) = self.live_stop_registry.lock() {
                    *reg = None;
                }
                if let Some(mut live) = self.live.take() {
                    live.stop_motion();
                    let final_tel = live.shutdown_and_telemetry();
                    if final_tel.outputs_confirmed_off() {
                        self.latched_outputs_disarm_state =
                            fabsbp_protocol::live_manual::OutputsDisarmState::ConfirmedOff;
                        self.latched_outputs_disarm_error = None;
                    } else {
                        self.latched_outputs_disarm_state =
                            fabsbp_protocol::live_manual::OutputsDisarmState::UnconfirmedUnknown;
                        self.latched_outputs_disarm_error = Some(final_tel.last_error.unwrap_or_else(
                            || {
                                "Déconnexion : COUPURE SORTIES NON CONFIRMÉE — vérifiez physiquement la broche et le bouton E-Stop"
                                    .to_owned()
                            },
                        ));
                    }
                    drop(live);
                }
                self.refresh_interrupted_recovery();
                Ok(DaemonResponse::Snapshot(Box::new(self.snapshot())))
            }
            DaemonRequest::LiveSetDryRunUnlocked { unlocked } => {
                if let Some(ref mut live) = self.live {
                    live.set_dry_run_unlocked(*unlocked)?;
                }
                Ok(DaemonResponse::Snapshot(Box::new(self.snapshot())))
            }
            DaemonRequest::LiveSetSpindleUnlocked {
                unlocked,
                qualification_confirmed,
            } => {
                if let Some(ref mut live) = self.live {
                    live.set_spindle_outputs_unlocked(*unlocked, *qualification_confirmed)?;
                }
                Ok(DaemonResponse::Snapshot(Box::new(self.snapshot())))
            }
            DaemonRequest::LiveSetSpindle { active, rpm } => {
                let profile = self.sim.engine.profile().clone();
                let Some(ref mut live) = self.live else {
                    return Err(DaemonError::Ipc(
                        "commande broche réelle refusée : contrôleur V2xx non connecté".to_owned(),
                    ));
                };
                live.set_live_spindle(*active, *rpm, &profile)?;
                Ok(DaemonResponse::Snapshot(Box::new(self.snapshot())))
            }
            DaemonRequest::LiveSetSpindleRpm { rpm } => {
                let profile = self.sim.engine.profile().clone();
                let Some(ref mut live) = self.live else {
                    return Err(DaemonError::Ipc(
                        "réglage RPM réel refusé : contrôleur V2xx non connecté".to_owned(),
                    ));
                };
                live.set_live_spindle_rpm(*rpm, &profile)?;
                Ok(DaemonResponse::Snapshot(Box::new(self.snapshot())))
            }
            DaemonRequest::LiveRenewContinuousJog { lease_id } => {
                let Some(ref live) = self.live else {
                    return Err(DaemonError::Ipc(
                        "renouvellement bail jog refusé : contrôleur V2xx non connecté".to_owned(),
                    ));
                };
                if !live.renew_continuous_jog(*lease_id) {
                    return Err(DaemonError::Ipc(format!(
                        "bail jog continu expiré ou identifiant invalide (lease_id={lease_id})"
                    )));
                }
                Ok(DaemonResponse::Snapshot(Box::new(self.snapshot())))
            }
            DaemonRequest::LiveStopMotion => {
                if !stop_already_triggered {
                    if let Some(ref live) = self.live {
                        live.stop_motion();
                    }
                }
                Ok(DaemonResponse::Snapshot(Box::new(self.snapshot())))
            }
            DaemonRequest::LiveStartContinuousJog {
                axis,
                dir,
                speed_mm_s,
            } => {
                let parsed_axis = match axis.to_ascii_lowercase().as_str() {
                    "x" => fabsbp_protocol::live_constrained_motion::ConstrainedAxis::X,
                    "y" => fabsbp_protocol::live_constrained_motion::ConstrainedAxis::Y,
                    "z" => fabsbp_protocol::live_constrained_motion::ConstrainedAxis::Z,
                    other => {
                        return Err(DaemonError::Ipc(format!("axe de jog inconnu : {other}")));
                    }
                };
                let Some(ref live) = self.live else {
                    return Err(DaemonError::Ipc(
                        "jog continu refusé : contrôleur V2xx non connecté".to_owned(),
                    ));
                };
                let profile = self.sim.engine.profile();
                let lease_id =
                    live.start_continuous_jog(parsed_axis, *dir, *speed_mm_s, profile)?;
                Ok(DaemonResponse::JogLeaseStarted {
                    lease_id,
                    snapshot: Box::new(self.snapshot()),
                })
            }
            DaemonRequest::ShutdownIfIdle => Ok(DaemonResponse::ShutdownAck {
                accepted: self.is_idle_for_shutdown(),
            }),
            DaemonRequest::LoadSbpFile { path } => {
                if self.has_active_job() {
                    return Err(DaemonError::Ipc(
                        "impossible de charger un autre fichier .sbp pendant qu'un job est actif ou en pause — arrêtez d'abord le job en cours"
                            .to_owned(),
                    ));
                }
                let preview = self.sim.load_sbp_file(path)?;
                self.refresh_interrupted_recovery();
                Ok(DaemonResponse::JobLoaded {
                    snapshot: Box::new(self.snapshot()),
                    preview: Box::new(preview),
                })
            }
            DaemonRequest::InspectInterruptedJournal => {
                self.refresh_interrupted_recovery();
                Ok(DaemonResponse::Snapshot(Box::new(self.snapshot())))
            }
            DaemonRequest::DismissInterruptedJournal => {
                if let Some(ref assessment) = self.interrupted_recovery {
                    self.dismissed_recovery_journals
                        .push(assessment.journal_path.clone());
                }
                self.interrupted_recovery = None;
                self.sim.last_recovery_plan = None;
                self.refresh_interrupted_recovery();
                Ok(DaemonResponse::Snapshot(Box::new(self.snapshot())))
            }
            DaemonRequest::SaveWorkOriginPreset {
                name,
                source_file,
                note,
            } => {
                let profile = self.sim.engine.profile();
                let env = &profile.capabilities.envelope_mm;
                let (ms, ox, oy) = if let Some(ref live) = self.live {
                    let (x, y) = live.current_work_origin_xy();
                    (live.current_machine_state(), x, y)
                } else {
                    let tel = self.sim.telemetry();
                    (
                        tel.machine_state,
                        tel.work_origin_machine_mm.x,
                        tel.work_origin_machine_mm.y,
                    )
                };
                if ms.homed_axes.get(&fabsbp_core::Axis::X)
                    != Some(&fabsbp_core::TrustLevel::Trusted)
                    || ms.homed_axes.get(&fabsbp_core::Axis::Y)
                        != Some(&fabsbp_core::TrustLevel::Trusted)
                {
                    return Err(DaemonError::Ipc(
                        "mémorisation refusée : référencement absolu XY (IN2/IN3) requis avant d'enregistrer un repère"
                            .to_owned(),
                    ));
                }
                if ms.x_work_origin_trust != fabsbp_core::TrustLevel::Trusted
                    || ms.y_work_origin_trust != fabsbp_core::TrustLevel::Trusted
                {
                    return Err(DaemonError::Ipc(
                        "mémorisation refusée : posez d'abord X0 et Y0 avant d'enregistrer le repère"
                            .to_owned(),
                    ));
                }
                if ox < -0.5
                    || ox > env.x_max_mm.value() + 0.5
                    || oy < -0.5
                    || oy > env.y_max_mm.value() + 0.5
                {
                    return Err(DaemonError::Ipc(format!(
                        "mémorisation refusée : origine ({ox:.2}, {oy:.2}) hors enveloppe plateau"
                    )));
                }
                let effective_source = source_file
                    .clone()
                    .or_else(|| self.sim.engine.plan().map(|p| p.source_file.clone()));
                let provenance = if self.live.is_some() {
                    WorkOriginProvenance::LiveMachine
                } else {
                    WorkOriginProvenance::Simulated
                };
                let profile_id = Some(profile.id.clone());
                let profile_revision = Some(profile.revision);
                self.work_origins.upsert(
                    name,
                    effective_source,
                    ox,
                    oy,
                    ms.z_reference_surface,
                    note.clone(),
                    provenance,
                    profile_id,
                    profile_revision,
                )?;
                Ok(DaemonResponse::Snapshot(Box::new(self.snapshot())))
            }
            DaemonRequest::ApplyWorkOriginPreset {
                id,
                confirm_unverified_or_other_profile,
            } => {
                if self.has_active_job() {
                    return Err(DaemonError::Ipc(
                        "impossible de restaurer un repère XY pendant qu'un job est actif ou en pause"
                            .to_owned(),
                    ));
                }
                let preset = self.work_origins.get(id).cloned().ok_or_else(|| {
                    DaemonError::Ipc(format!("repère d'origine XY introuvable : {id}"))
                })?;
                if self.live.is_some() && preset.provenance == WorkOriginProvenance::Simulated {
                    return Err(DaemonError::Ipc(format!(
                        "restauration refusée sur machine réelle : le repère « {} » provient d'une simulation (enregistrez-le sur la machine référencée)",
                        preset.name
                    )));
                }
                let active_profile_id = self.sim.engine.profile().id.clone();
                let is_legacy = preset.provenance == WorkOriginProvenance::LegacyUnverified;
                let other_profile = preset
                    .profile_id
                    .as_deref()
                    .filter(|pid| *pid != active_profile_id);
                if (is_legacy || other_profile.is_some()) && !*confirm_unverified_or_other_profile {
                    let mut reasons = Vec::new();
                    if is_legacy {
                        reasons.push("provenance ancienne non confirmée".to_owned());
                    }
                    if let Some(pid) = other_profile {
                        reasons.push(format!(
                            "enregistré sur un autre profil ({pid} != {active_profile_id})"
                        ));
                    }
                    return Err(DaemonError::Ipc(format!(
                        "revalidation explicite requise avant de restaurer « {} » : {}",
                        preset.name,
                        reasons.join(" ; ")
                    )));
                }
                let env = &self.sim.engine.profile().capabilities.envelope_mm;
                if preset.machine_x_mm < -0.5
                    || preset.machine_x_mm > env.x_max_mm.value() + 0.5
                    || preset.machine_y_mm < -0.5
                    || preset.machine_y_mm > env.y_max_mm.value() + 0.5
                {
                    return Err(DaemonError::Ipc(format!(
                        "restauration refusée : repère « {} » ({:.2}, {:.2}) hors enveloppe du profil actif",
                        preset.name, preset.machine_x_mm, preset.machine_y_mm
                    )));
                }
                let ms = if let Some(ref live) = self.live {
                    live.current_machine_state()
                } else {
                    self.sim.telemetry().machine_state
                };
                if ms.homed_axes.get(&fabsbp_core::Axis::X)
                    != Some(&fabsbp_core::TrustLevel::Trusted)
                    || ms.homed_axes.get(&fabsbp_core::Axis::Y)
                        != Some(&fabsbp_core::TrustLevel::Trusted)
                {
                    return Err(DaemonError::Ipc(
                        "restauration refusée : référencement absolu XY (IN2/IN3) requis avant de restaurer une origine mémorisée"
                            .to_owned(),
                    ));
                }
                // Strictly restores XY work origin ONLY — NEVER modifies or trusts Z0 (`R-029`).
                if let Some(ref mut live) = self.live {
                    live.set_work_origin_xy(preset.machine_x_mm, preset.machine_y_mm);
                } else {
                    self.sim
                        .set_work_origin(preset.machine_x_mm, preset.machine_y_mm);
                }
                Ok(DaemonResponse::Snapshot(Box::new(self.snapshot())))
            }
            DaemonRequest::DeleteWorkOriginPreset { id } => {
                let _ = self.work_origins.delete(id)?;
                Ok(DaemonResponse::Snapshot(Box::new(self.snapshot())))
            }
            DaemonRequest::RemoteListAddresses => Ok(DaemonResponse::RemoteAddresses {
                addresses: remote_web::detect_lan_ipv4s(),
            }),
            DaemonRequest::RemoteStartSession {
                ttl_secs,
                locale,
                display_units,
                bind_loopback_only,
                bind_address,
            } => {
                let address = if *bind_loopback_only {
                    std::net::Ipv4Addr::LOCALHOST
                } else {
                    let available = remote_web::detect_lan_ipv4s();
                    match (bind_address, available.as_slice()) {
                        (Some(ip), _) if available.contains(ip) => *ip,
                        (None, [ip]) => *ip,
                        _ => {
                            return Err(DaemonError::Ipc(
                                "sélectionnez l’adresse réseau de l’atelier".into(),
                            ))
                        }
                    }
                };
                self.close_remote_session();
                let (status, one_time_password) = self.remote.start_session(
                    *ttl_secs,
                    locale.clone(),
                    display_units.clone(),
                    address,
                )?;
                Ok(DaemonResponse::RemoteSessionStarted {
                    status,
                    one_time_password,
                    snapshot: Box::new(self.snapshot()),
                })
            }
            DaemonRequest::RemoteStopSession | DaemonRequest::RemoteRevokeClient => {
                self.close_remote_session();
                Ok(DaemonResponse::Snapshot(Box::new(self.snapshot())))
            }
            DaemonRequest::RemoteExportCaCert => {
                let (pem, fingerprint_sha256) = self.remote.export_ca_certificate()?;
                Ok(DaemonResponse::RemoteCaCertificate {
                    pem,
                    fingerprint_sha256,
                })
            }
            DaemonRequest::RemoteUpdatePreferences {
                locale,
                display_units,
            } => {
                self.remote.update_preferences(locale, display_units);
                Ok(DaemonResponse::Snapshot(Box::new(self.snapshot())))
            }
            DaemonRequest::ListProfiles
            | DaemonRequest::GetActiveProfile
            | DaemonRequest::LoadProfile { .. }
            | DaemonRequest::SelectProfile { .. }
            | DaemonRequest::ValidateProfile { .. }
            | DaemonRequest::SaveProfile { .. }
            | DaemonRequest::SetJobOverride { .. } => self.handle_profile_action(&envelope.payload),
            other => self.handle_sim_action(other, stop_already_triggered),
        }
    }

    fn handle_profile_action(
        &mut self,
        req: &DaemonRequest,
    ) -> Result<DaemonResponse, DaemonError> {
        match req {
            DaemonRequest::ListProfiles => {
                Ok(DaemonResponse::ProfileList(self.sim.list_profiles()))
            }
            DaemonRequest::GetActiveProfile => Ok(DaemonResponse::ProfileDocument(Box::new(
                self.sim.active_profile_document(),
            ))),
            DaemonRequest::LoadProfile { path } => Ok(DaemonResponse::ProfileDocument(Box::new(
                self.sim.load_profile(path)?,
            ))),
            DaemonRequest::SelectProfile { path } => {
                if self.has_active_job() {
                    return Err(DaemonError::Ipc(
                        "impossible de changer de profil machine pendant qu'un job est actif ou en pause"
                            .to_owned(),
                    ));
                }
                let document = self.sim.select_profile(path)?;
                self.refresh_interrupted_recovery();
                Ok(DaemonResponse::ProfileSelected {
                    snapshot: Box::new(self.snapshot()),
                    document: Box::new(document),
                })
            }
            DaemonRequest::ValidateProfile { profile } => {
                let report = validate_profile(profile);
                Ok(DaemonResponse::ProfileValidation(
                    ProfileValidationDto::from(&report),
                ))
            }
            DaemonRequest::SaveProfile {
                profile,
                create_new,
                activate,
            } => {
                let touches_active = *activate || profile.id == self.sim.engine.profile().id;
                if touches_active && self.has_active_job() {
                    return Err(DaemonError::Ipc(
                        "impossible de modifier ou d'activer le profil courant pendant qu'un job est actif ou en pause"
                            .to_owned(),
                    ));
                }
                match self
                    .sim
                    .save_profile((**profile).clone(), *create_new, *activate)?
                {
                    SaveProfileOutcome::Saved(document) => Ok(DaemonResponse::ProfileSaved {
                        snapshot: Box::new(self.snapshot()),
                        document,
                        list: self.sim.list_profiles(),
                    }),
                    SaveProfileOutcome::Invalid {
                        validation,
                        message,
                    } => Ok(DaemonResponse::ProfileValidationError {
                        validation,
                        message,
                    }),
                }
            }
            DaemonRequest::SetJobOverride { job_override } => {
                if self.has_active_job() {
                    return Err(DaemonError::Ipc(
                        "impossible de modifier les réglages de tâche pendant qu'un job est actif ou en pause"
                            .to_owned(),
                    ));
                }
                self.sim.set_job_override(job_override.clone());
                Ok(DaemonResponse::Snapshot(Box::new(self.snapshot())))
            }
            _ => unreachable!("non-profile request routed to handle_profile_action"),
        }
    }

    fn handle_sim_action(
        &mut self,
        req: &DaemonRequest,
        stop_already_triggered: bool,
    ) -> Result<DaemonResponse, DaemonError> {
        if self.live.is_some() {
            return self.handle_live_manual_action(req, stop_already_triggered);
        }
        match req {
            DaemonRequest::SimHomeXy => self.sim.home_xy(),
            DaemonRequest::SimSetWorkOrigin { x_mm, y_mm } => {
                self.sim.set_work_origin(*x_mm, *y_mm);
            }
            DaemonRequest::SimSetWorkOriginAxis { axis, position_mm } => {
                let parsed = match axis.to_ascii_lowercase().as_str() {
                    "x" => fabsbp_core::Axis::X,
                    "y" => fabsbp_core::Axis::Y,
                    other => {
                        return Err(DaemonError::Ipc(format!(
                            "axe d'origine travail invalide (attendu x ou y) : {other}"
                        )));
                    }
                };
                self.sim.set_work_origin_axis(parsed, *position_mm);
            }
            DaemonRequest::SimSetZReference { surface, method } => {
                self.sim.set_z_reference(*surface, *method);
            }
            DaemonRequest::SimConfirmToolFixture => self.sim.confirm_tool_fixture(),
            DaemonRequest::SimStartJob => self.sim.start_job()?,
            DaemonRequest::SimStepBatch { max_events } => self.sim.step_batch(*max_events)?,
            DaemonRequest::SimRequestPause => self.sim.request_pause()?,
            DaemonRequest::SimManualJog {
                dx_mm,
                dy_mm,
                dz_mm,
                ..
            } => self.sim.manual_jog(fabsbp_core::Point3Mm {
                x: *dx_mm,
                y: *dy_mm,
                z: *dz_mm,
            })?,
            DaemonRequest::SimGoTo {
                x_mm,
                y_mm,
                z_mm,
                safe_z_first,
                ..
            } => self.sim.go_to(*x_mm, *y_mm, *z_mm, *safe_z_first)?,
            DaemonRequest::SimPrepareReentry => self.sim.prepare_reentry()?,
            DaemonRequest::SimResumeJob => self.sim.resume_job()?,
            DaemonRequest::SimAbortJob => self.sim.abort_job()?,
            DaemonRequest::SimSetFeedOverride { pct } => self.sim.set_feed_override(*pct)?,
            DaemonRequest::SimSetContourConfig {
                mode,
                max_deviation_mm,
                arc_chord_tolerance_mm,
            } => {
                if self.has_active_job() {
                    return Err(DaemonError::Ipc(
                        "impossible de changer le mode de contour pendant qu'un job est actif ou en pause"
                            .to_owned(),
                    ));
                }
                self.sim
                    .set_contour_config(mode, *max_deviation_mm, *arc_chord_tolerance_mm)?;
                self.refresh_interrupted_recovery();
            }
            DaemonRequest::SimToggleDust { active } => {
                self.sim.dust_active = *active;
                self.sim.refresh_preflight();
            }
            DaemonRequest::SimInjectFault { fault } => self.sim.inject_fault(fault)?,
            DaemonRequest::SimResetFault => self.sim.reset_fault(),
            DaemonRequest::RunWorkflowStep {
                sequence,
                step_index,
            } => self.sim.run_workflow_step(*sequence, *step_index)?,
            DaemonRequest::RunPostJobSequence => self.sim.run_post_job_sequence()?,
            DaemonRequest::TriggerToolChange => self.sim.trigger_tool_change()?,
            DaemonRequest::SimGoToToolChange => self.sim.go_to_tool_change_position()?,
            _ => {}
        }
        Ok(DaemonResponse::Snapshot(Box::new(self.snapshot())))
    }

    #[allow(clippy::too_many_lines)]
    fn handle_live_manual_action(
        &mut self,
        req: &DaemonRequest,
        stop_already_triggered: bool,
    ) -> Result<DaemonResponse, DaemonError> {
        let profile = self.sim.engine.profile().clone();
        let Some(ref mut live) = self.live else {
            return Err(DaemonError::Ipc("session V2xx réelle inactive".to_owned()));
        };
        match req {
            DaemonRequest::SimManualJog {
                dx_mm,
                dy_mm,
                dz_mm,
                speed_mm_s,
            } => {
                live.manual_jog(
                    fabsbp_core::Point3Mm {
                        x: *dx_mm,
                        y: *dy_mm,
                        z: *dz_mm,
                    },
                    *speed_mm_s,
                    &profile,
                )?;
            }
            DaemonRequest::SimGoTo {
                x_mm,
                y_mm,
                z_mm,
                safe_z_first,
                speed_mm_s,
            } => {
                live.go_to_work(*x_mm, *y_mm, *z_mm, *safe_z_first, *speed_mm_s, &profile)?;
            }
            DaemonRequest::SimSetWorkOrigin { x_mm, y_mm } => {
                live.set_work_origin_xy(*x_mm, *y_mm);
            }
            DaemonRequest::SimSetWorkOriginAxis { axis, position_mm } => {
                let parsed = match axis.to_ascii_lowercase().as_str() {
                    "x" => fabsbp_core::Axis::X,
                    "y" => fabsbp_core::Axis::Y,
                    other => {
                        return Err(DaemonError::Ipc(format!(
                            "axe d'origine travail invalide (attendu x ou y) : {other}"
                        )));
                    }
                };
                live.set_work_origin_axis(parsed, *position_mm);
            }
            DaemonRequest::SimSetZReference { surface, method } => {
                live.set_z_reference(*surface, *method, &profile)?;
            }
            DaemonRequest::SimConfirmToolFixture => {
                live.confirm_tool_fixture();
            }
            DaemonRequest::SimRequestPause => {
                live.pause_job();
            }
            DaemonRequest::SimPrepareReentry => {
                live.prepare_reentry()?;
            }
            DaemonRequest::SimResumeJob => {
                live.resume_job()?;
            }
            DaemonRequest::SimAbortJob => {
                live.abort_job_with_signal(stop_already_triggered);
            }
            DaemonRequest::SimSetFeedOverride { pct } => {
                live.set_feed_override(*pct);
                let _ = self.sim.set_feed_override(*pct);
            }
            DaemonRequest::SimSetContourConfig {
                mode,
                max_deviation_mm,
                arc_chord_tolerance_mm,
            } => {
                if live.has_active_job() {
                    return Err(DaemonError::Ipc(
                        "impossible de changer le mode de contour pendant qu'un job est actif ou en pause"
                            .to_owned(),
                    ));
                }
                self.sim
                    .set_contour_config(mode, *max_deviation_mm, *arc_chord_tolerance_mm)?;
                self.refresh_interrupted_recovery();
            }
            DaemonRequest::SimHomeXy => {
                live.start_home_xy(&profile)?;
            }
            DaemonRequest::LiveStartGuidedRecovery {
                operator_checks_confirmed,
            } => {
                self.refresh_interrupted_recovery();
                if let Some(ref reason) = self
                    .interrupted_recovery
                    .as_ref()
                    .and_then(|a| a.refusal_reason.clone())
                {
                    return Err(DaemonError::Ipc(format!(
                        "reprise refusée par le journal durable : {reason}"
                    )));
                }
                let recovery = self
                    .interrupted_recovery
                    .as_ref()
                    .and_then(|a| a.plan.clone())
                    .ok_or_else(|| {
                        DaemonError::Ipc(
                            "aucun plan de reprise disponible pour le fichier chargé".to_owned(),
                        )
                    })?;
                let plan = self.sim.engine.plan().ok_or_else(|| {
                    DaemonError::Ipc(
                        "aucun fichier .sbp chargé — ouvrez un .sbp avant de reprendre".to_owned(),
                    )
                })?;
                let live = self
                    .live
                    .as_mut()
                    .ok_or_else(|| DaemonError::Ipc("session V2xx réelle inactive".to_owned()))?;
                live.start_recovery_dry_run_job(
                    plan,
                    self.sim.engine.timeline(),
                    &profile,
                    self.sim.contour_config,
                    &recovery,
                    *operator_checks_confirmed,
                )?;
                if let Some(ref assessment) = self.interrupted_recovery {
                    self.dismissed_recovery_journals
                        .push(assessment.journal_path.clone());
                }
                self.interrupted_recovery = None;
            }
            DaemonRequest::SimStartJob => {
                let plan = self.sim.engine.plan().ok_or_else(|| {
                    DaemonError::Ipc(
                        "aucun fichier .sbp chargé — ouvrez un .sbp avant de démarrer".to_owned(),
                    )
                })?;
                live.start_dry_run_job(
                    plan,
                    self.sim.engine.timeline(),
                    &profile,
                    self.sim.contour_config,
                )?;
            }
            DaemonRequest::RunPostJobSequence => {
                live.run_post_job_park(&profile)?;
            }
            DaemonRequest::SimToggleDust { active } => {
                live.set_live_dust(*active, &profile)?;
            }
            _ => {
                return Err(DaemonError::Ipc(
                    "action non autorisée en mode réel LEVEL 5/6 (broche et sorties 0xF0 verrouillées à 0x00)"
                        .to_owned(),
                ));
            }
        }
        Ok(DaemonResponse::Snapshot(Box::new(self.snapshot())))
    }

    fn current_machine_and_work_poses_mm(&self) -> (fabsbp_core::Point3Mm, fabsbp_core::Point3Mm) {
        if let Some(ref live) = self.live {
            live.current_poses_mm()
        } else {
            let machine = self.sim.engine.current_machine_pose_mm();
            let origin = self.sim.telemetry().work_origin_machine_mm;
            let work = fabsbp_core::Point3Mm {
                x: machine.x - origin.x,
                y: machine.y - origin.y,
                z: machine.z - origin.z,
            };
            (machine, work)
        }
    }

    fn remote_telemetry_age_ms(&self, now_ms: u64) -> Option<u64> {
        match &self.live {
            Some(live) => now_ms.checked_sub(live.telemetry().last_st50_observed_epoch_ms?),
            None => Some(0),
        }
    }

    fn stop_owned_motion(&mut self, already_signaled: bool) {
        self.sim.stop_motion();
        if !already_signaled {
            if let Some(ref live) = self.live {
                live.stop_motion();
            }
        }
    }

    fn close_remote_session(&mut self) {
        if let Some(already) = self.remote.stop_session() {
            self.stop_owned_motion(already);
        }
    }

    fn compute_probe_context_hash(&self, snap: &DaemonSnapshot) -> String {
        use sha2::{Digest, Sha256};
        let (mp, _) = self.current_machine_and_work_poses_mm();
        let plan_sha = self
            .sim
            .engine
            .plan()
            .map_or("", |p| p.plan_sha256.as_str());
        let in4 = snap
            .controller_state
            .reported_inputs
            .get(&4)
            .copied()
            .unwrap_or(false);
        let raw = format!(
            "live={}|auth={}|pos={:x},{:x},{:x}|prof={}:{}|plan={}:{}|surface={:?}|in4={}|lc={:?}",
            snap.live_mode,
            snap.authority.as_u8(),
            mp.x.to_bits(),
            mp.y.to_bits(),
            mp.z.to_bits(),
            snap.active_profile_id,
            snap.active_profile_revision,
            plan_sha,
            snap.preview_revision,
            snap.resolved_requirements.required_z_surface,
            in4,
            snap.execution_state.lifecycle
        );
        let digest = Sha256::digest(raw.as_bytes());
        let mut hex = String::with_capacity(32);
        for b in &digest[..16] {
            use std::fmt::Write as _;
            let _ = write!(hex, "{b:02x}");
        }
        hex
    }
}

impl<T: ControllerTransport + Send + 'static> RemoteDaemonTarget for MachineDaemon<T> {
    #[allow(clippy::too_many_lines)]
    fn remote_mobile_state(
        &mut self,
        locale: &str,
        display_units: &str,
        active_controller: RemoteActiveController,
    ) -> RemoteMobileStateDto {
        self.sim.advance_async_motion();
        let snap = self.snapshot_with_remote(RemoteSessionStatusDto::default());
        let now_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX));
        let (machine_pos_mm, work_pos_mm) = self.current_machine_and_work_poses_mm();
        let xy_homed = snap.machine_state.homed_axes.get(&fabsbp_core::Axis::X)
            == Some(&fabsbp_core::TrustLevel::Trusted)
            && snap.machine_state.homed_axes.get(&fabsbp_core::Axis::Y)
                == Some(&fabsbp_core::TrustLevel::Trusted);
        let xy_origin_trusted =
            snap.machine_state.xy_work_origin_trust == fabsbp_core::TrustLevel::Trusted;
        let z_reference_trusted =
            snap.machine_state.z_reference_trust == fabsbp_core::TrustLevel::Trusted;
        let expected_job_z_surface = snap.resolved_requirements.required_z_surface;
        let target_z_surface = snap
            .machine_state
            .z_reference_surface
            .unwrap_or(expected_job_z_surface);
        let profile = self.sim.engine.profile();
        let z_plate_enabled = profile
            .workshop
            .z_plate
            .as_ref()
            .is_some_and(|zp| zp.enabled);
        let z_plate_thickness_mm = profile
            .workshop
            .z_plate
            .as_ref()
            .filter(|zp| zp.enabled)
            .map(|zp| zp.thickness_mm.value());
        let in4 = snap
            .controller_state
            .reported_inputs
            .get(&4)
            .copied()
            .unwrap_or(false);
        let has_alarm = snap.execution_state.lifecycle == ExecutionLifecycle::Faulted
            || snap.controller_state.connection == fabsbp_core::ControllerConnection::Faulted
            || in4
            || snap.live_outputs_disarm_state
                == fabsbp_protocol::live_manual::OutputsDisarmState::UnconfirmedUnknown;
        let alarm_message = if has_alarm {
            snap.live_last_error.clone().or_else(|| {
                if in4 {
                    Some("Arrêt matériel IN4 actif".to_owned())
                } else {
                    Some("Alarme machine active".to_owned())
                }
            })
        } else {
            None
        };
        let loaded_job_name = self.sim.engine.plan().map(|p| {
            std::path::Path::new(&p.source_file)
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or(&p.source_file)
                .to_owned()
        });
        let connected = if snap.live_mode {
            snap.controller_state.connection == fabsbp_core::ControllerConnection::ConnectedActive
        } else {
            true
        };
        let prov = match snap.position_provenance {
            fabsbp_protocol::live_manual::PositionProvenance::ControllerSt50 => "controller_st50",
            fabsbp_protocol::live_manual::PositionProvenance::QueueProjected => "queue_projected",
            fabsbp_protocol::live_manual::PositionProvenance::Simulated => "simulated",
            fabsbp_protocol::live_manual::PositionProvenance::Unknown => "unknown",
        };
        let probe_context_hash = self.compute_probe_context_hash(&snap);
        RemoteMobileStateDto {
            server_epoch_ms: now_ms,
            telemetry_age_ms: self.remote_telemetry_age_ms(now_ms),
            control_epoch: 0,
            active_probe_id: None,
            live_mode: snap.live_mode,
            connected,
            authority_level: snap.authority.as_u8(),
            locale: locale.to_owned(),
            display_units: display_units.to_owned(),
            machine_pos_mm,
            work_pos_mm,
            position_provenance: prov.to_owned(),
            xy_homed,
            xy_origin_trusted,
            z_reference_trusted,
            z_reference_surface: snap.machine_state.z_reference_surface,
            target_z_surface,
            expected_job_z_surface,
            z_plate_enabled,
            z_plate_thickness_mm,
            lifecycle: snap.execution_state.lifecycle,
            moving: snap.live_moving,
            pause_requested: snap.execution_state.lifecycle == ExecutionLifecycle::PauseRequested,
            has_alarm,
            alarm_message,
            loaded_job_name,
            probe_context_hash,
            active_controller,
        }
    }

    fn remote_step_jog(&mut self, axis: fabsbp_core::Axis, step_mm: f64) -> Result<(), String> {
        self.sim.advance_async_motion();
        if !step_mm.is_finite() || step_mm.abs() < 1e-6 || step_mm.abs() > 50.0 {
            return Err("incrément de jog mobile hors limites autorisées (<= 50 mm)".to_owned());
        }
        if self.has_active_job() {
            return Err(
                "jog mobile interdit pendant un programme actif ou en pause (repositionnement réservé au poste)"
                    .to_owned(),
            );
        }
        let delta = match axis {
            fabsbp_core::Axis::X => fabsbp_core::Point3Mm {
                x: step_mm,
                y: 0.0,
                z: 0.0,
            },
            fabsbp_core::Axis::Y => fabsbp_core::Point3Mm {
                x: 0.0,
                y: step_mm,
                z: 0.0,
            },
            fabsbp_core::Axis::Z => fabsbp_core::Point3Mm {
                x: 0.0,
                y: 0.0,
                z: step_mm,
            },
        };
        if let Some(ref live) = self.live {
            let profile = self.sim.engine.profile().clone();
            live.manual_jog(delta, None, &profile)
                .map_err(|e| e.to_string())
        } else {
            self.sim.manual_jog(delta).map_err(|e| e.to_string())
        }
    }

    fn remote_start_hold_jog(&mut self, axis: fabsbp_core::Axis, dir: i8) -> Result<u64, String> {
        self.sim.advance_async_motion();
        if self.has_active_job() {
            return Err("jog maintenu interdit pendant un programme actif ou en pause".to_owned());
        }
        if let Some(ref live) = self.live {
            let profile = self.sim.engine.profile().clone();
            let c_axis = match axis {
                fabsbp_core::Axis::X => {
                    fabsbp_protocol::live_constrained_motion::ConstrainedAxis::X
                }
                fabsbp_core::Axis::Y => {
                    fabsbp_protocol::live_constrained_motion::ConstrainedAxis::Y
                }
                fabsbp_core::Axis::Z => {
                    fabsbp_protocol::live_constrained_motion::ConstrainedAxis::Z
                }
            };
            live.start_continuous_jog(c_axis, dir, None, &profile)
                .map_err(|e| e.to_string())
        } else {
            self.sim
                .start_continuous_jog(axis, dir, None)
                .map_err(|e| e.to_string())
        }
    }

    fn remote_renew_hold_jog(&mut self, lease_id: u64) -> Result<bool, String> {
        if let Some(ref live) = self.live {
            Ok(live.renew_continuous_jog(lease_id))
        } else {
            Ok(self.sim.renew_continuous_jog(lease_id))
        }
    }

    fn remote_operation_id(&mut self) -> Option<u64> {
        if let Some(live) = &self.live {
            live.operation_id()
        } else {
            self.sim.active_probe_id()
        }
    }

    fn remote_observation_age_ms(&self) -> Option<u64> {
        self.remote_telemetry_age_ms(remote_web::current_epoch_ms())
    }

    fn remote_stop_motion(&mut self, already_signaled: bool) {
        self.stop_owned_motion(already_signaled);
    }

    fn remote_start_z_probe(
        &mut self,
        target_surface: ZReferenceSurface,
        observed_surface: ZReferenceSurface,
        plate_confirmed: bool,
        clip_confirmed: bool,
        expected_context_hash: &str,
    ) -> Result<u64, String> {
        self.sim.advance_async_motion();
        if !plate_confirmed || !clip_confirmed {
            return Err(
                "palpage Z refusé : confirmez la mise en place de la cale ET de la pince crocodile"
                    .to_owned(),
            );
        }
        if observed_surface != target_surface {
            return Err(
                "palpage Z refusé : discordance entre la surface visée et la surface observée sous la fraise"
                    .to_owned(),
            );
        }
        if self.has_active_job() {
            return Err("palpage Z interdit pendant un programme actif ou en pause".to_owned());
        }
        let snap = self.snapshot_with_remote(RemoteSessionStatusDto::default());
        let expected_job_surface = snap.resolved_requirements.required_z_surface;
        if self.sim.engine.plan().is_some()
            && target_surface != expected_job_surface
            && snap.authority != HardwareAuthorityLevel::Level6AutomatedNonCuttingJob
        {
            return Err(format!(
                "palpage Z refusé : la surface demandée ({target_surface:?}) ne correspond pas à la surface exigée par le programme ({expected_job_surface:?})"
            ));
        }
        let actual_hash = self.compute_probe_context_hash(&snap);
        if expected_context_hash.is_empty() || expected_context_hash != actual_hash {
            return Err(
                "palpage Z refusé : contexte machine/programme modifié depuis l'ouverture de la confirmation"
                    .to_owned(),
            );
        }
        if let Some(ref mut live) = self.live {
            let profile = self.sim.engine.profile().clone();
            live.start_z_probe(target_surface, &profile)
                .map_err(|e| e.to_string())
        } else {
            self.sim
                .start_interruptible_z_probe(target_surface, Duration::from_millis(280))
                .map_err(|e| e.to_string())
        }
    }

    fn remote_request_pause(&mut self) -> Result<(), String> {
        if let Some(ref live) = self.live {
            live.pause_job();
            Ok(())
        } else {
            self.sim.request_pause().map_err(|e| e.to_string())
        }
    }

    fn remote_request_stop(&mut self, already_signaled: bool) {
        self.sim.stop_motion();
        if let Some(ref live) = self.live {
            let already_signaled = already_signaled && live.stop_handle().covers_active_operation();
            if live.has_active_job() {
                live.abort_job_with_signal(already_signaled);
            } else if !already_signaled {
                live.stop_motion();
            }
        } else {
            let lc = self.sim.telemetry().lifecycle;
            if matches!(
                lc,
                ExecutionLifecycle::Running
                    | ExecutionLifecycle::PauseRequested
                    | ExecutionLifecycle::PauseConfirmed
                    | ExecutionLifecycle::ManualIntervention
                    | ExecutionLifecycle::ResumePreparation
            ) {
                let _ = self.sim.abort_job();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn active_remote_password_excluded_from_actual_ipc_snapshot() {
        let directory =
            std::env::temp_dir().join(format!("fabsbp-secret-test-{}", std::process::id()));
        let mut daemon = MachineDaemon::new_offline();
        daemon.set_remote_tls_dir(directory.clone());
        let (_, password) = daemon
            .remote
            .start_session_in_memory_for_test(60, "fr", "mm")
            .unwrap();
        let response = daemon
            .handle_request(&DaemonRequestEnvelope {
                protocol_version: IPC_PROTOCOL_VERSION,
                request_id: 1,
                payload: DaemonRequest::GetSnapshot,
            })
            .unwrap();
        assert!(matches!(&response, DaemonResponse::Snapshot(s) if s.remote_control.active));
        assert!(!serde_json::to_string(&response)
            .unwrap()
            .contains(&password));
        drop(daemon);
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn offline_daemon_caps_authority_and_roundtrips_ipc_snapshot() {
        let mut daemon = MachineDaemon::with_transport(
            HardwareAuthorityLevel::Level8ControlledCutting,
            OfflineNullTransport,
        );
        assert_eq!(
            daemon.authority(),
            HardwareAuthorityLevel::Level0OfflineOnly
        );

        let req = DaemonRequestEnvelope {
            protocol_version: IPC_PROTOCOL_VERSION,
            request_id: 1,
            payload: DaemonRequest::GetSnapshot,
        };
        let resp = daemon
            .handle_request(&req)
            .expect("snapshot request succeeds");
        let json = serde_json::to_string(&resp).expect("response serializes");
        let parsed: DaemonResponse = serde_json::from_str(&json).expect("response deserializes");
        assert_eq!(resp, parsed);
    }

    #[test]
    fn daemon_rejects_mismatched_ipc_protocol_version() {
        let mut daemon = MachineDaemon::new_offline();
        let req = DaemonRequestEnvelope {
            protocol_version: 99,
            request_id: 2,
            payload: DaemonRequest::Ping,
        };
        let err = daemon.handle_request(&req).unwrap_err();
        assert_eq!(
            err,
            DaemonError::UnsupportedProtocolVersion {
                received: 99,
                expected: IPC_PROTOCOL_VERSION
            }
        );
    }

    #[cfg(unix)]
    #[test]
    fn unix_socket_daemon_survives_client_disconnect_and_serves_reconnected_ui() {
        use crate::ipc_unix::{ping_unix_daemon, send_unix_request, serve_unix_socket};
        use std::sync::atomic::{AtomicBool, Ordering};
        use std::sync::{Arc, Mutex};
        use std::time::{Duration, SystemTime, UNIX_EPOCH};

        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let sock = std::env::temp_dir().join(format!("fabsbp-test-{nanos}.sock"));
        let daemon = Arc::new(Mutex::new(MachineDaemon::new_offline()));
        let stop = Arc::new(AtomicBool::new(false));

        let srv_sock = sock.clone();
        let srv_stop = stop.clone();
        let handle = std::thread::spawn(move || {
            let _ = serve_unix_socket(&srv_sock, &daemon, &srv_stop);
        });

        // Wait until Unix socket is listening.
        for _ in 0..40 {
            if ping_unix_daemon(&sock).is_ok() {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }

        // Client 1 (simulated UI before crash) sends WindowBlurStopJog and disconnects.
        let blur_resp = send_unix_request(
            &sock,
            &DaemonRequestEnvelope {
                protocol_version: IPC_PROTOCOL_VERSION,
                request_id: 10,
                payload: DaemonRequest::WindowBlurStopJog,
            },
        )
        .unwrap();
        assert_eq!(
            blur_resp,
            DaemonResponse::JogStoppedOnBlur { blur_stop_count: 1 }
        );

        // Client 2 (restarted UI) reconnects and sees the exact surviving daemon state.
        let snap_resp = send_unix_request(
            &sock,
            &DaemonRequestEnvelope {
                protocol_version: IPC_PROTOCOL_VERSION,
                request_id: 11,
                payload: DaemonRequest::GetSnapshot,
            },
        )
        .unwrap();
        match snap_resp {
            DaemonResponse::Snapshot(snap) => {
                assert_eq!(snap.blur_stop_count, 1);
                assert_eq!(snap.daemon_pid, std::process::id());
                assert_eq!(snap.authority, HardwareAuthorityLevel::Level0OfflineOnly);
            }
            other => panic!("unexpected response: {other:?}"),
        }

        // Clean idle shutdown via IPC.
        let bye = send_unix_request(
            &sock,
            &DaemonRequestEnvelope {
                protocol_version: IPC_PROTOCOL_VERSION,
                request_id: 12,
                payload: DaemonRequest::ShutdownIfIdle,
            },
        )
        .unwrap();
        assert_eq!(bye, DaemonResponse::ShutdownAck { accepted: true });

        stop.store(true, Ordering::Relaxed);
        let _ = handle.join();
        let _ = std::fs::remove_file(&sock);
    }

    fn load_workshop_profile() -> fabsbp_profile::MachineProfile {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .to_path_buf();
        let raw = std::fs::read_to_string(root.join("profiles/shopbot-prs-atelier.toml")).unwrap();
        fabsbp_profile::parse_profile_toml(&raw).unwrap()
    }

    fn load_workshop_plan(rel: &str) -> fabsbp_sbp::ExecutionPlan {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .to_path_buf();
        let raw = std::fs::read_to_string(root.join(rel)).unwrap();
        fabsbp_sbp::compile_sbp(rel, &raw).unwrap()
    }

    fn temp_journal(name: &str) -> std::path::PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("fabsbp-m8-{name}-{nanos}.ndjson"))
    }

    #[test]
    fn preflight_blocks_unready_setup_z_mismatch_and_work_origin_overflow() {
        use crate::engine::{EngineError, SimulationEngine};
        use fabsbp_core::{Point3Mm, ZEstablishmentMethod, ZReferenceSurface};

        let profile = load_workshop_profile();
        let tr9 = load_workshop_plan("tests/fixtures/sbp/atelier/tr9.sbp");
        let mut engine = SimulationEngine::new(profile);
        engine.load_job("m8-preflight", tr9, None).unwrap();

        // 1. Default unready machine state must block start.
        assert!(matches!(
            engine.start_job(None),
            Err(EngineError::PreflightBlocked { .. })
        ));

        // 2. Ready setup with wrong Z surface (StockTop instead of Spoilboard declared by tr9) blocks.
        engine.simulate_machine_homing_xy();
        engine.set_work_origin_xy(Point3Mm {
            x: 10.0,
            y: 10.0,
            z: 0.0,
        });
        engine.set_z_reference(
            ZReferenceSurface::StockTop,
            ZEstablishmentMethod::MotorizedZPlate,
        );
        engine.confirm_tool_and_fixture();
        let rep = engine.run_preflight(None).unwrap();
        assert!(!rep.passed);

        // 3. Correct Spoilboard surface, but work_origin X=1 mm -> tr9 X_min=-3 mm -> -2 mm < 0 blocks!
        engine.set_z_reference(
            ZReferenceSurface::Spoilboard,
            ZEstablishmentMethod::MotorizedZPlate,
        );
        engine.set_work_origin_xy(Point3Mm {
            x: 1.0,
            y: 10.0,
            z: 0.0,
        });
        let rep_neg = engine.run_preflight(None).unwrap();
        assert!(!rep_neg.passed);
        assert!(rep_neg.blockers.iter().any(|b| b.contains("-X")));

        // 4. work_origin X=50 mm -> tr9 X_max=567.15 mm -> 617.15 mm > 600 mm blocks!
        engine.set_work_origin_xy(Point3Mm {
            x: 50.0,
            y: 10.0,
            z: 0.0,
        });
        let rep_pos = engine.run_preflight(None).unwrap();
        assert!(!rep_pos.passed);
        assert!(rep_pos.blockers.iter().any(|b| b.contains("+X")));

        // 5. work_origin X=10 mm, Y=10 mm -> fits inside 600x1200 mm -> preflight PASSES!
        engine.set_work_origin_xy(Point3Mm {
            x: 10.0,
            y: 10.0,
            z: 0.0,
        });
        let rep_ok = engine.run_preflight(None).unwrap();
        assert!(rep_ok.passed, "blockers: {:?}", rep_ok.blockers);
    }

    #[test]
    fn engine_runs_workshop_job_with_pause_manual_jog_reentry_and_soft_limits() {
        use crate::engine::{EngineError, SimulationEngine};
        use fabsbp_core::{ExecutionLifecycle, Point3Mm, ZEstablishmentMethod, ZReferenceSurface};

        let profile = load_workshop_profile();
        let plan = load_workshop_plan("tests/fixtures/sbp/atelier/trophee.sbp");
        let journal_path = temp_journal("pause-reentry");

        let mut engine = SimulationEngine::new(profile);
        engine
            .load_job("m8-trophee", plan, Some(&journal_path))
            .unwrap();
        engine.simulate_machine_homing_xy();
        engine.set_work_origin_xy(Point3Mm {
            x: 20.0,
            y: 20.0,
            z: 0.0,
        });
        engine.set_z_reference(
            ZReferenceSurface::StockTop,
            ZEstablishmentMethod::MotorizedZPlate,
        );
        engine.confirm_tool_and_fixture();
        engine.start_job(None).unwrap();
        engine.set_feed_override(85).unwrap();

        // Advance 25 events, then request operator pause.
        let _ = engine.run_until_stop(25).unwrap();
        engine.request_pause().unwrap();
        assert_eq!(
            engine.telemetry().lifecycle,
            ExecutionLifecycle::PauseConfirmed
        );

        // Soft limit must refuse jogging outside the 600 mm X bed!
        assert!(matches!(
            engine.manual_jog_while_paused(Point3Mm {
                x: 700.0,
                y: 0.0,
                z: 0.0,
            }),
            Err(EngineError::SoftLimit(_))
        ));

        // Valid manual jog during pause locks direct resume.
        engine
            .manual_jog_while_paused(Point3Mm {
                x: 10.0,
                y: 5.0,
                z: 10.0,
            })
            .unwrap();
        assert!(matches!(
            engine.resume_job(),
            Err(EngineError::ReentryRequiredAfterManualJog)
        ));

        // Prepare SafeZ -> XY -> Z re-entry, then resume to completion.
        engine.prepare_reentry().unwrap();
        engine.resume_job().unwrap();
        let _ = engine.run_until_stop(5_000).unwrap();

        let tel = engine.telemetry();
        assert_eq!(tel.lifecycle, ExecutionLifecycle::Completed);
        assert!(tel.blocks_confirmed_total > 0);
        assert_eq!(tel.blocks_buffered_total, tel.blocks_confirmed_total);
        assert_eq!(tel.spindle_rpm_confirmed, Some(14_850));

        let _ = std::fs::remove_file(journal_path);
    }

    #[test]
    fn engine_executes_tr9_with_72_arcs_and_in4_stop_fault_triggers_faulted() {
        use crate::engine::{EngineError, SimulationEngine};
        use fabsbp_core::{ExecutionLifecycle, Point3Mm, ZEstablishmentMethod, ZReferenceSurface};
        use fabsbp_journal::FailureClass;
        use fabsbp_protocol::fake::InjectedFault;

        let profile = load_workshop_profile();
        let tr9 = load_workshop_plan("tests/fixtures/sbp/atelier/tr9.sbp");
        let mut engine = SimulationEngine::new(profile.clone());
        engine.load_job("m8-tr9-full", tr9.clone(), None).unwrap();
        engine.simulate_machine_homing_xy();
        engine.set_work_origin_xy(Point3Mm {
            x: 10.0,
            y: 10.0,
            z: 0.0,
        });
        engine.set_z_reference(
            ZReferenceSurface::Spoilboard,
            ZEstablishmentMethod::MotorizedZPlate,
        );
        engine.confirm_tool_and_fixture();
        engine.start_job(None).unwrap();
        let _ = engine.run_until_stop(10_000).unwrap();
        let tel = engine.telemetry();
        assert_eq!(tel.lifecycle, ExecutionLifecycle::Completed);
        assert!(tel.blocks_confirmed_total > 500);

        // Now verify IN4 Stop fault injection transitions cleanly to Faulted.
        let mut engine_in4 = SimulationEngine::new(profile);
        engine_in4.load_job("m8-tr9-in4", tr9, None).unwrap();
        engine_in4.simulate_machine_homing_xy();
        engine_in4.set_work_origin_xy(Point3Mm {
            x: 10.0,
            y: 10.0,
            z: 0.0,
        });
        engine_in4.set_z_reference(
            ZReferenceSurface::Spoilboard,
            ZEstablishmentMethod::MotorizedZPlate,
        );
        engine_in4.confirm_tool_and_fixture();
        engine_in4.start_job(None).unwrap();
        let _ = engine_in4.run_until_stop(10).unwrap();
        engine_in4.inject_fault(InjectedFault::TriggerStopInputIn4);
        assert!(matches!(
            engine_in4.step_next_event(),
            Err(EngineError::HardwareStopInputIn4)
        ));
        assert_eq!(
            engine_in4.telemetry().lifecycle,
            ExecutionLifecycle::Faulted
        );
        assert_eq!(
            engine_in4.last_fault_class(),
            Some(FailureClass::EmergencyStopOrIntervention)
        );
    }

    #[test]
    fn engine_fault_injection_degrades_trust_and_produces_guided_recovery_from_journal() {
        use crate::engine::{EngineError, SimulationEngine};
        use fabsbp_core::{
            Axis, ExecutionLifecycle, Point3Mm, TrustLevel, ZEstablishmentMethod, ZReferenceSurface,
        };
        use fabsbp_journal::{FailureClass, RecoveryStrategy};
        use fabsbp_protocol::fake::InjectedFault;

        let profile = load_workshop_profile();
        let plan = load_workshop_plan("tests/fixtures/sbp/atelier/contour-1.sbp");
        let journal_path = temp_journal("usb-fault");

        let mut engine = SimulationEngine::new(profile);
        engine
            .load_job("m8-fault", plan, Some(&journal_path))
            .unwrap();
        engine.simulate_machine_homing_xy();
        engine.set_work_origin_xy(Point3Mm {
            x: 15.0,
            y: 15.0,
            z: 0.0,
        });
        engine.set_z_reference(
            ZReferenceSurface::StockTop,
            ZEstablishmentMethod::MotorizedZPlate,
        );
        engine.confirm_tool_and_fixture();
        engine.start_job(None).unwrap();

        let _ = engine.run_until_stop(15).unwrap();
        engine.inject_fault(InjectedFault::DisconnectOnNextTransfer);
        let err = engine.step_next_event().unwrap_err();
        assert!(matches!(err, EngineError::Protocol(_)));

        let tel = engine.telemetry();
        assert_eq!(tel.lifecycle, ExecutionLifecycle::Faulted);
        assert!(matches!(
            tel.machine_state.homed_axes.get(&Axis::X),
            Some(TrustLevel::Invalidated { .. })
        ));
        assert_eq!(
            engine.last_fault_class(),
            Some(FailureClass::HostUsbDisconnect)
        );

        let recovery = engine
            .plan_recovery_from_disk(&journal_path, FailureClass::HostUsbDisconnect)
            .unwrap();
        assert_eq!(recovery.strategy, RecoveryStrategy::GuidedRecovery);
        assert!(!recovery.required_operator_checks.is_empty());
        assert!(!recovery.reentry_steps.is_empty());

        let _ = std::fs::remove_file(journal_path);
    }

    #[test]
    fn ipc_loads_workshop_sbp_checks_shifted_bounds_and_steps_live_simulation() {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .to_path_buf();
        let tr9_path = root.join("tests/fixtures/sbp/atelier/tr9.sbp");
        let mut daemon = MachineDaemon::new_offline();

        let loaded = daemon
            .handle_request(&DaemonRequestEnvelope {
                protocol_version: IPC_PROTOCOL_VERSION,
                request_id: 1,
                payload: DaemonRequest::LoadSbpFile {
                    path: tr9_path.to_string_lossy().to_string(),
                },
            })
            .unwrap();
        match loaded {
            DaemonResponse::JobLoaded { preview, .. } => {
                assert_eq!(preview.source_file, "tr9.sbp");
                assert!(preview.segments.len() > 2_000);
                assert_eq!(
                    preview.declared_z_surface,
                    Some(ZReferenceSurface::Spoilboard)
                );
            }
            other => panic!("expected JobLoaded, got {other:?}"),
        }

        // Complete setup with X0=50 mm -> out of bounds (+X 617.15 > 600) must block start!
        for payload in [
            DaemonRequest::SimHomeXy,
            DaemonRequest::SimSetWorkOrigin {
                x_mm: 50.0,
                y_mm: 10.0,
            },
            DaemonRequest::SimSetZReference {
                surface: ZReferenceSurface::Spoilboard,
                method: ZEstablishmentMethod::MotorizedZPlate,
            },
            DaemonRequest::SimConfirmToolFixture,
        ] {
            daemon
                .handle_request(&DaemonRequestEnvelope {
                    protocol_version: IPC_PROTOCOL_VERSION,
                    request_id: 2,
                    payload,
                })
                .unwrap();
        }
        assert!(daemon
            .handle_request(&DaemonRequestEnvelope {
                protocol_version: IPC_PROTOCOL_VERSION,
                request_id: 3,
                payload: DaemonRequest::SimStartJob,
            })
            .is_err());

        // Shift X0=10 mm -> fits -> start + step + override succeeds!
        daemon
            .handle_request(&DaemonRequestEnvelope {
                protocol_version: IPC_PROTOCOL_VERSION,
                request_id: 4,
                payload: DaemonRequest::SimSetWorkOrigin {
                    x_mm: 10.0,
                    y_mm: 10.0,
                },
            })
            .unwrap();
        daemon
            .handle_request(&DaemonRequestEnvelope {
                protocol_version: IPC_PROTOCOL_VERSION,
                request_id: 5,
                payload: DaemonRequest::SimToggleDust { active: true },
            })
            .unwrap();
        daemon
            .handle_request(&DaemonRequestEnvelope {
                protocol_version: IPC_PROTOCOL_VERSION,
                request_id: 6,
                payload: DaemonRequest::SimStartJob,
            })
            .unwrap();
        daemon
            .handle_request(&DaemonRequestEnvelope {
                protocol_version: IPC_PROTOCOL_VERSION,
                request_id: 6,
                payload: DaemonRequest::SimSetFeedOverride { pct: 80 },
            })
            .unwrap();
        let stepped = daemon
            .handle_request(&DaemonRequestEnvelope {
                protocol_version: IPC_PROTOCOL_VERSION,
                request_id: 7,
                payload: DaemonRequest::SimStepBatch { max_events: 25 },
            })
            .unwrap();
        match stepped {
            DaemonResponse::Snapshot(snap) => {
                assert_eq!(snap.completed_event_index, 25);
                assert_eq!(snap.execution_state.lifecycle, ExecutionLifecycle::Running);
            }
            other => panic!("expected Snapshot, got {other:?}"),
        }
    }

    #[test]
    fn setting_x0_or_y0_preserves_physical_machine_position_and_zeroes_only_that_axis() {
        let mut daemon = MachineDaemon::new_offline();

        // 1. Home XY -> physical head at Machine (0, 0).
        // 2. Set initial work origin (10, 10) -> head still at Machine (0, 0), Work (-10, -10).
        // 3. Jog +50 X, +35 Y -> head at Machine (50, 35), Work (40, 25).
        for payload in [
            DaemonRequest::SimHomeXy,
            DaemonRequest::SimSetWorkOrigin {
                x_mm: 10.0,
                y_mm: 10.0,
            },
            DaemonRequest::SimManualJog {
                dx_mm: 50.0,
                dy_mm: 35.0,
                dz_mm: 0.0,
                speed_mm_s: None,
            },
        ] {
            daemon
                .handle_request(&DaemonRequestEnvelope {
                    protocol_version: IPC_PROTOCOL_VERSION,
                    request_id: 1,
                    payload,
                })
                .unwrap();
        }

        // Now user clicks "Définir X0" at current Machine X = 50 (keeping Y origin at 10):
        let resp = daemon
            .handle_request(&DaemonRequestEnvelope {
                protocol_version: IPC_PROTOCOL_VERSION,
                request_id: 2,
                payload: DaemonRequest::SimSetWorkOrigin {
                    x_mm: 50.0,
                    y_mm: 10.0,
                },
            })
            .unwrap();
        let DaemonResponse::Snapshot(snap) = resp else {
            panic!("expected Snapshot");
        };
        let work = snap.controller_state.reported_position_mm.unwrap();
        let origin = snap.engine_telemetry.unwrap().work_origin_machine_mm;
        let machine_x = origin.x + work.x;
        let machine_y = origin.y + work.y;

        // Physical head MUST NOT move!
        assert!((machine_x - 50.0).abs() < 0.05, "machine_x={machine_x}");
        assert!((machine_y - 35.0).abs() < 0.05, "machine_y={machine_y}");
        // Work X is now 0.00 mm while Work Y remains 25.00 mm!
        assert!(work.x.abs() < 0.05, "work.x={}", work.x);
        assert!((work.y - 25.0).abs() < 0.05, "work.y={}", work.y);

        // Soft limit must still forbid jogging below Machine X = 0!
        let neg_jog = daemon.handle_request(&DaemonRequestEnvelope {
            protocol_version: IPC_PROTOCOL_VERSION,
            request_id: 3,
            payload: DaemonRequest::SimManualJog {
                dx_mm: -60.0,
                dy_mm: 0.0,
                dz_mm: 0.0,
                speed_mm_s: None,
            },
        });
        assert!(
            neg_jog.is_err(),
            "jogging into negative machine X must be refused"
        );
    }

    #[test]
    fn ipc_profile_wizard_save_reload_rejects_invalid_and_bumps_revision() {
        let dir = std::env::temp_dir().join(format!("fabsbp-m93-profiles-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create temp profiles dir");

        let mut daemon = MachineDaemon::new_offline_with_profiles_dir(dir.clone());
        let active_resp = daemon
            .handle_request(&DaemonRequestEnvelope {
                protocol_version: IPC_PROTOCOL_VERSION,
                request_id: 1,
                payload: DaemonRequest::GetActiveProfile,
            })
            .expect("get active profile");
        let DaemonResponse::ProfileDocument(mut doc) = active_resp else {
            panic!("expected ProfileDocument");
        };

        // 1. Create a brand new profile via wizard flow (create_new = true).
        doc.profile.id = "Atelier Test M93".to_owned();
        doc.profile.name = "ShopBot Test M9.3".to_owned();
        let save_resp = daemon
            .handle_request(&DaemonRequestEnvelope {
                protocol_version: IPC_PROTOCOL_VERSION,
                request_id: 2,
                payload: DaemonRequest::SaveProfile {
                    profile: Box::new(doc.profile.clone()),
                    create_new: true,
                    activate: true,
                },
            })
            .expect("save new profile");
        let DaemonResponse::ProfileSaved {
            snapshot,
            document: saved_doc,
            list,
        } = save_resp
        else {
            panic!("expected ProfileSaved");
        };
        assert_eq!(saved_doc.profile.id, "atelier-test-m93");
        assert_eq!(saved_doc.profile.revision, 1);
        assert_eq!(snapshot.active_profile_id, "atelier-test-m93");
        assert_eq!(list.len(), 1);

        // Reload from disk with a fresh parse and confirm exact roundtrip + validation.
        let disk_raw = std::fs::read_to_string(&saved_doc.path).expect("read saved toml");
        let reparsed = fabsbp_profile::parse_profile_toml(&disk_raw).expect("valid toml");
        assert_eq!(reparsed, saved_doc.profile);
        assert!(validate_profile(&reparsed).is_valid());

        // 2. Reject invalid promotion while placeholders remain (PROF-008) & negative X (PROF-003).
        let mut bad = saved_doc.profile.clone();
        bad.capabilities.envelope_mm.x_max_mm =
            fabsbp_profile::MeasuredValue::Confirmed { value: -50.0 };
        bad.lifecycle = fabsbp_profile::ProfileLifecycle::SoftwareValidated;
        let bad_resp = daemon
            .handle_request(&DaemonRequestEnvelope {
                protocol_version: IPC_PROTOCOL_VERSION,
                request_id: 3,
                payload: DaemonRequest::SaveProfile {
                    profile: Box::new(bad),
                    create_new: false,
                    activate: true,
                },
            })
            .expect("returns validation error variant");
        match bad_resp {
            DaemonResponse::ProfileValidationError { validation, .. } => {
                assert!(!validation.is_valid);
                assert!(validation.errors.iter().any(|e| e.code == "PROF-003"));
                assert!(validation.errors.iter().any(|e| e.code == "PROF-008"));
            }
            other => panic!("expected ProfileValidationError, got {other:?}"),
        }
        // Disk file MUST remain untouched at revision 1!
        let still_disk = std::fs::read_to_string(&saved_doc.path).expect("disk unchanged");
        assert_eq!(still_disk, disk_raw);

        // 3. Valid edit (dust output pin OUT5 -> OUT6) increments revision to 2.
        let mut updated = saved_doc.profile.clone();
        updated.workshop.dust_extraction.wired = true;
        updated.workshop.dust_extraction.mode = fabsbp_profile::DustExtractionMode::OutputRelay;
        updated.workshop.dust_extraction.output_pin =
            Some(fabsbp_profile::MeasuredValue::Confirmed { value: 6 });
        let upd_resp = daemon
            .handle_request(&DaemonRequestEnvelope {
                protocol_version: IPC_PROTOCOL_VERSION,
                request_id: 4,
                payload: DaemonRequest::SaveProfile {
                    profile: Box::new(updated),
                    create_new: false,
                    activate: true,
                },
            })
            .expect("update succeeds");
        let DaemonResponse::ProfileSaved {
            document: upd_doc, ..
        } = upd_resp
        else {
            panic!("expected ProfileSaved");
        };
        assert_eq!(upd_doc.profile.revision, 2);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn ipc_job_override_never_mutates_base_profile_on_disk() {
        let dir = std::env::temp_dir().join(format!("fabsbp-m93-override-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create temp dir");

        let mut daemon = MachineDaemon::new_offline_with_profiles_dir(dir.clone());
        let DaemonResponse::ProfileDocument(doc) = daemon
            .handle_request(&DaemonRequestEnvelope {
                protocol_version: IPC_PROTOCOL_VERSION,
                request_id: 1,
                payload: DaemonRequest::GetActiveProfile,
            })
            .unwrap()
        else {
            panic!("expected ProfileDocument");
        };
        let DaemonResponse::ProfileSaved {
            document: saved_doc,
            ..
        } = daemon
            .handle_request(&DaemonRequestEnvelope {
                protocol_version: IPC_PROTOCOL_VERSION,
                request_id: 2,
                payload: DaemonRequest::SaveProfile {
                    profile: Box::new(doc.profile),
                    create_new: true,
                    activate: true,
                },
            })
            .unwrap()
        else {
            panic!("expected ProfileSaved");
        };
        let before_toml = std::fs::read_to_string(&saved_doc.path).expect("read before");

        // Apply temporary per-job override (StockTop instead of Spoilboard).
        let DaemonResponse::Snapshot(snap) = daemon
            .handle_request(&DaemonRequestEnvelope {
                protocol_version: IPC_PROTOCOL_VERSION,
                request_id: 3,
                payload: DaemonRequest::SetJobOverride {
                    job_override: Some(JobSetupOverride {
                        required_z_surface: Some(ZReferenceSurface::StockTop),
                        ..Default::default()
                    }),
                },
            })
            .unwrap()
        else {
            panic!("expected Snapshot");
        };
        assert_eq!(
            snap.resolved_requirements.required_z_surface,
            ZReferenceSurface::StockTop
        );
        assert!(snap.active_job_override.is_some());

        // Base profile file on disk and active profile default_z_surface MUST remain untouched!
        let after_toml = std::fs::read_to_string(&saved_doc.path).expect("read after");
        assert_eq!(before_toml, after_toml);
        assert_eq!(
            daemon.sim.engine.profile().workflow.default_z_surface,
            ZReferenceSurface::Spoilboard
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[allow(clippy::too_many_lines)]
    fn m9a_guided_pre_job_tool_change_invalidation_and_post_job_park_logged() {
        let mut daemon = MachineDaemon::new_offline();
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let tr9_path = root.join("tests/fixtures/sbp/atelier/tr9.sbp");

        // 1. Load tr9.sbp (Spoilboard). Start MUST be refused until all pre-job steps pass.
        daemon
            .handle_request(&DaemonRequestEnvelope {
                protocol_version: IPC_PROTOCOL_VERSION,
                request_id: 1,
                payload: DaemonRequest::LoadSbpFile {
                    path: tr9_path.to_string_lossy().into_owned(),
                },
            })
            .expect("load tr9");
        assert!(
            daemon
                .handle_request(&DaemonRequestEnvelope {
                    protocol_version: IPC_PROTOCOL_VERSION,
                    request_id: 2,
                    payload: DaemonRequest::SimStartJob,
                })
                .is_err(),
            "start must be blocked while pre-job steps are incomplete"
        );

        // 2. Run every pre-job step in order (dust is NOT in the checklist — auto-starts on SimStartJob!).
        let pre_count = daemon.snapshot().workflow.pre_job_steps.len();
        assert_eq!(pre_count, 4);
        for idx in 0..pre_count {
            daemon
                .handle_request(&DaemonRequestEnvelope {
                    protocol_version: IPC_PROTOCOL_VERSION,
                    request_id: 10 + idx as u64,
                    payload: DaemonRequest::RunWorkflowStep {
                        sequence: WorkflowSequenceKind::PreJob,
                        step_index: idx,
                    },
                })
                .expect("pre-job step succeeds");
            if idx == 1 {
                daemon
                    .handle_request(&DaemonRequestEnvelope {
                        protocol_version: IPC_PROTOCOL_VERSION,
                        request_id: 100,
                        payload: DaemonRequest::SimSetWorkOrigin {
                            x_mm: 10.0,
                            y_mm: 10.0,
                        },
                    })
                    .unwrap();
            }
        }
        let ready_snap = daemon.snapshot();
        assert!(ready_snap.workflow.pre_job_ready);
        assert!(
            !ready_snap.dust_active,
            "dust stays off until SimStartJob turns it on automatically"
        );

        // Reloading another job in the same session preserves all trusted setup!
        daemon
            .handle_request(&DaemonRequestEnvelope {
                protocol_version: IPC_PROTOCOL_VERSION,
                request_id: 25,
                payload: DaemonRequest::LoadSbpFile {
                    path: tr9_path.to_string_lossy().into_owned(),
                },
            })
            .expect("reload second job in same session");
        assert!(
            daemon.snapshot().workflow.pre_job_ready,
            "session trust must persist across files without redoing the checklist"
        );

        // Starting the job automatically turns on dust extraction!
        let DaemonResponse::Snapshot(started) = daemon
            .handle_request(&DaemonRequestEnvelope {
                protocol_version: IPC_PROTOCOL_VERSION,
                request_id: 26,
                payload: DaemonRequest::SimStartJob,
            })
            .expect("start job succeeds")
        else {
            panic!("expected Snapshot");
        };
        assert!(
            started.dust_active,
            "dust extraction must turn on automatically on SimStartJob"
        );
        daemon
            .handle_request(&DaemonRequestEnvelope {
                protocol_version: IPC_PROTOCOL_VERSION,
                request_id: 27,
                payload: DaemonRequest::SimRequestPause,
            })
            .expect("pause before tool change");

        // 3. Trigger tool change -> MUST invalidate Z0 ONLY while preserving XY trust!
        let DaemonResponse::Snapshot(after_tc) = daemon
            .handle_request(&DaemonRequestEnvelope {
                protocol_version: IPC_PROTOCOL_VERSION,
                request_id: 30,
                payload: DaemonRequest::TriggerToolChange,
            })
            .expect("trigger tool change")
        else {
            panic!("expected Snapshot");
        };
        assert!(!after_tc.workflow.pre_job_ready);
        assert_eq!(
            after_tc.machine_state.xy_work_origin_trust,
            fabsbp_core::TrustLevel::Trusted
        );
        assert!(matches!(
            after_tc.machine_state.z_reference_trust,
            fabsbp_core::TrustLevel::Invalidated { .. }
        ));
        assert!(after_tc.workflow.pre_job_steps.iter().any(|s| {
            s.action_kind == "establish_z_reference"
                && matches!(
                    s.status,
                    crate::workflow::WorkflowStepStatus::Invalidated { .. }
                )
        }));

        // 4. Execute tool-change sequence -> moves to tool-change position, re-probes Z0, confirms tool!
        let tc_count = after_tc.workflow.tool_change_steps.len();
        for idx in 0..tc_count {
            daemon
                .handle_request(&DaemonRequestEnvelope {
                    protocol_version: IPC_PROTOCOL_VERSION,
                    request_id: 40 + idx as u64,
                    payload: DaemonRequest::RunWorkflowStep {
                        sequence: WorkflowSequenceKind::ToolChange,
                        step_index: idx,
                    },
                })
                .expect("tool-change step succeeds");
        }
        let after_tc_done = daemon.snapshot();
        assert!(after_tc_done.workflow.pre_job_ready);
        assert_eq!(
            after_tc_done.machine_state.z_reference_trust,
            fabsbp_core::TrustLevel::Trusted
        );

        // 5. Execute post-job sequence in order (spindle stop -> SafeZ -> MoveToPark -> dust off).
        let DaemonResponse::Snapshot(after_post) = daemon
            .handle_request(&DaemonRequestEnvelope {
                protocol_version: IPC_PROTOCOL_VERSION,
                request_id: 60,
                payload: DaemonRequest::RunPostJobSequence,
            })
            .expect("run post-job sequence")
        else {
            panic!("expected Snapshot");
        };
        assert!(!after_post.dust_active);
        assert!(after_post
            .workflow
            .post_job_steps
            .iter()
            .all(|s| matches!(s.status, crate::workflow::WorkflowStepStatus::Satisfied)));
        let park = crate::workflow::effective_park_position(daemon.sim.engine.profile());
        let final_pose = daemon.sim.engine.current_machine_pose_mm();
        assert!((final_pose.x - park.x).abs() < 0.2);
        assert!((final_pose.y - park.y).abs() < 0.2);

        // 6. Verify timestamped workflow + tool-change entries were persisted in the durable journal!
        let replay =
            fabsbp_journal::load_journal(&daemon.sim.journal_path).expect("replay journal");
        assert!(replay.entries.iter().any(|e| matches!(
            e.kind,
            fabsbp_journal::JournalRecordKind::ToolChangeInvalidatedZ { .. }
        )));
        assert!(replay
            .entries
            .iter()
            .any(|e| matches!(e.kind, fabsbp_journal::JournalRecordKind::WorkflowStepExecuted { ref sequence, .. } if sequence == "post_job")));
    }

    #[test]
    fn continuous_z_jog_budget_enforces_spoilboard_floor_while_preserving_stock_top() {
        use crate::live_bridge::compute_continuous_z_budget_mm;
        use fabsbp_core::ZReferenceSurface;

        // Spoilboard referenced: downward budget capped strictly at height above Z=0.
        assert!(
            (compute_continuous_z_budget_mm(
                -1,
                12.5,
                152.4,
                true,
                Some(ZReferenceSurface::Spoilboard)
            ) - 12.5)
                .abs()
                < 1e-6
        );
        // At or below spoilboard (<= 0.05 mm): zero budget (blocked immediately).
        assert!(
            (compute_continuous_z_budget_mm(
                -1,
                0.04,
                152.4,
                true,
                Some(ZReferenceSurface::Spoilboard)
            ))
            .abs()
                < 1e-6
        );
        assert!(
            (compute_continuous_z_budget_mm(
                -1,
                -1.0,
                152.4,
                true,
                Some(ZReferenceSurface::Spoilboard)
            ))
            .abs()
                < 1e-6
        );
        // Upward budget when trusted: remaining distance to z_travel.
        assert!(
            (compute_continuous_z_budget_mm(
                1,
                52.4,
                152.4,
                true,
                Some(ZReferenceSurface::Spoilboard)
            ) - 100.0)
                .abs()
                < 1e-6
        );
        // StockTop or untrusted Z: negative plunges remain allowed up to full travel.
        assert!(
            (compute_continuous_z_budget_mm(
                -1,
                0.0,
                152.4,
                true,
                Some(ZReferenceSurface::StockTop)
            ) - 152.4)
                .abs()
                < 1e-6
        );
        assert!(
            (compute_continuous_z_budget_mm(
                -1,
                0.0,
                152.4,
                false,
                Some(ZReferenceSurface::Spoilboard)
            ) - 152.4)
                .abs()
                < 1e-6
        );
    }

    #[test]
    fn preflight_rejects_arc_whose_bulge_exits_machine_envelope() {
        // Semicircle starts at (20, 5) and ends at (40, 5), CCW with R=10 -> bulges to Y = -5!
        let src = "SA\nVD,,,1\nMS,20,10\nJ2,20,5\nCG,,40,5,10,0,T,-1\n";
        let plan = fabsbp_sbp::compile_sbp("arc-oob.sbp", src).expect("compiles");
        let profile = fabsbp_profile::parse_profile_toml(include_str!(
            "../../../profiles/shopbot-prs-atelier.toml"
        ))
        .expect("profile");
        let mut engine = crate::engine::SimulationEngine::new(profile);
        engine.load_job("arc-oob", plan, None).expect("load job");
        engine.simulate_machine_homing_xy();
        engine.set_work_origin_xy(fabsbp_core::Point3Mm::default());
        engine.set_z_reference(
            fabsbp_core::ZReferenceSurface::Spoilboard,
            fabsbp_core::ZEstablishmentMethod::MotorizedZPlate,
        );
        engine.confirm_tool_and_fixture();
        let report = engine.run_preflight(None).expect("preflight");
        assert!(
            !report.passed,
            "preflight MUST block arc whose intermediate bulge goes to Y=-5 mm"
        );
        assert!(
            report.blockers.iter().any(|b| b.contains('Y')),
            "expected Y envelope blocker, got {:?}",
            report.blockers
        );
    }

    #[test]
    fn dry_run_conversion_preserves_operator_pauses_and_timed_dwells() {
        use crate::live_bridge::compile_plan_to_dry_run_steps;
        use fabsbp_protocol::live_dry_run::LiveDryRunStep;

        let src = "SA\nVD,,,1\nMS,20,10\nM2,10,0\nPAUSE \"Vérifier serrage\"\nPAUSE 2\nPAUSE\nM2,20,0\nEND\n";
        let plan = fabsbp_sbp::compile_sbp("pauses.sbp", src).expect("compiles");
        let steps = compile_plan_to_dry_run_steps(
            &plan,
            fabsbp_core::Point3Mm::default(),
            fabsbp_core::Point3Mm::default(),
            80.0,
            35.0,
        );
        let op_pauses: Vec<_> = steps
            .iter()
            .filter(|s| matches!(s, LiveDryRunStep::OperatorPause { .. }))
            .collect();
        let dwells: Vec<_> = steps
            .iter()
            .filter(|s| matches!(s, LiveDryRunStep::Dwell { .. }))
            .collect();
        assert_eq!(
            op_pauses.len(),
            2,
            "both PAUSE \"msg\" and bare PAUSE must become OperatorPause"
        );
        assert_eq!(dwells.len(), 1, "PAUSE 2 must become Dwell");
    }

    #[test]
    fn daemon_refuses_file_and_profile_replacement_while_job_active_or_paused() {
        let mut daemon = MachineDaemon::new_offline();
        let fixture = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/fixtures/sbp/synthetic/01-contour-metrique.sbp");
        let path_str = fixture.to_string_lossy().into_owned();

        // Load and prepare job.
        daemon
            .handle_request(&DaemonRequestEnvelope {
                protocol_version: IPC_PROTOCOL_VERSION,
                request_id: 1,
                payload: DaemonRequest::LoadSbpFile {
                    path: path_str.clone(),
                },
            })
            .expect("initial load");
        for req in [
            DaemonRequest::SimHomeXy,
            DaemonRequest::SimSetWorkOrigin {
                x_mm: 5.0,
                y_mm: 5.0,
            },
            DaemonRequest::SimSetZReference {
                surface: fabsbp_core::ZReferenceSurface::StockTop,
                method: fabsbp_core::ZEstablishmentMethod::MotorizedZPlate,
            },
            DaemonRequest::SimConfirmToolFixture,
            DaemonRequest::SimToggleDust { active: true },
            DaemonRequest::SetJobOverride {
                job_override: Some(fabsbp_profile::JobSetupOverride {
                    required_z_surface: Some(fabsbp_core::ZReferenceSurface::StockTop),
                    required_z_method: None,
                    require_dust_extraction_ready: None,
                    required_homing_axes: None,
                }),
            },
            DaemonRequest::SimStartJob,
        ] {
            daemon
                .handle_request(&DaemonRequestEnvelope {
                    protocol_version: IPC_PROTOCOL_VERSION,
                    request_id: 2,
                    payload: req,
                })
                .expect("prepare & start");
        }
        assert!(daemon.has_active_job());

        // Attempting to load another file or change override while Running must fail!
        let err_run = daemon.handle_request(&DaemonRequestEnvelope {
            protocol_version: IPC_PROTOCOL_VERSION,
            request_id: 3,
            payload: DaemonRequest::LoadSbpFile {
                path: path_str.clone(),
            },
        });
        assert!(
            err_run.is_err(),
            "LoadSbpFile must be rejected while Running"
        );

        // Pause and verify it stays frozen while Paused too.
        daemon
            .handle_request(&DaemonRequestEnvelope {
                protocol_version: IPC_PROTOCOL_VERSION,
                request_id: 4,
                payload: DaemonRequest::SimRequestPause,
            })
            .expect("pause");
        let err_paused = daemon.handle_request(&DaemonRequestEnvelope {
            protocol_version: IPC_PROTOCOL_VERSION,
            request_id: 5,
            payload: DaemonRequest::LoadSbpFile {
                path: path_str.clone(),
            },
        });
        assert!(
            err_paused.is_err(),
            "LoadSbpFile must be rejected while Paused"
        );

        // Abort unlocks file replacement cleanly.
        daemon
            .handle_request(&DaemonRequestEnvelope {
                protocol_version: IPC_PROTOCOL_VERSION,
                request_id: 6,
                payload: DaemonRequest::SimAbortJob,
            })
            .expect("abort");
        assert!(!daemon.has_active_job());
        daemon
            .handle_request(&DaemonRequestEnvelope {
                protocol_version: IPC_PROTOCOL_VERSION,
                request_id: 7,
                payload: DaemonRequest::LoadSbpFile { path: path_str },
            })
            .expect("load allowed after abort");
    }

    #[test]
    fn fallback_profile_blocks_live_connect_and_speed_ceiling_is_enforced_down_to_v2xx_blocks() {
        use crate::live_bridge::checked_profile_speed;
        use fabsbp_protocol::live_manual::{
            encode_ramped_linear_steps, V2XX_MIN_ENCODABLE_SPEED_MM_S,
        };
        use fabsbp_protocol::stepgen::STEPS_PER_MM_XY;
        use fabsbp_protocol::v2xx::{decode_step_stream, verify_motion_block};

        // 1. Profile ceiling below V2xx's minimum encodable timer rate (3.5 mm/s) MUST be refused
        //    explicitly instead of being silently raised by the encoder!
        assert!(checked_profile_speed(25.0, 8.0, 2.0, "jog XY").is_err());
        assert!(checked_profile_speed(0.1, 8.0, 0.2, "jog Z").is_err());

        // 2. Slow valid profile ceiling (5.0 mm/s) clamps cleanly and the resulting V2xx timer
        //    reloads NEVER exceed 5.0 mm/s!
        let spd = checked_profile_speed(25.0, 8.0, 5.0, "jog XY").expect("5.0 mm/s valid");
        assert!((spd - 5.0).abs() < 1e-6);
        assert!(spd >= V2XX_MIN_ENCODABLE_SPEED_MM_S);

        let blocks = encode_ramped_linear_steps([500, 0, 0], spd).expect("encode 5 mm/s");
        let mut concat = Vec::new();
        for blk in &blocks {
            concat.extend_from_slice(verify_motion_block(blk).expect("valid block"));
        }
        let decoded = decode_step_stream(&concat).expect("decode stream");
        assert_eq!(decoded.delta_steps, [500, 0, 0]);
        let reload = decoded.last_timer_reload.expect("timer reload present");
        let step_hz = 1_000_000.0 / f64::from(65_536_u32 - u32::from(reload));
        let encoded_mm_s = step_hz / STEPS_PER_MM_XY;
        assert!(
            encoded_mm_s <= 5.05,
            "encoded block velocity ({encoded_mm_s:.2} mm/s) must never exceed profile ceiling (5.0 mm/s)"
        );

        // 3. Fallback profile strictly blocks live hardware connection before USB!
        let mut daemon = MachineDaemon::new_offline();
        daemon.sim.profile_is_fallback = true;
        let snap = daemon.snapshot();
        assert!(snap.active_profile_is_fallback);
        assert_eq!(
            snap.position_provenance,
            fabsbp_protocol::live_manual::PositionProvenance::Simulated
        );
        let err = daemon.handle_request(&DaemonRequestEnvelope {
            protocol_version: IPC_PROTOCOL_VERSION,
            request_id: 99,
            payload: DaemonRequest::LiveConnectManual,
        });
        assert!(
            err.is_err(),
            "LiveConnectManual must fail closed when active profile is a simulation fallback"
        );

        // 4. LiveRenewContinuousJog returns an explicit error when rejected/disconnected.
        let renew_err = daemon.handle_request(&DaemonRequestEnvelope {
            protocol_version: IPC_PROTOCOL_VERSION,
            request_id: 100,
            payload: DaemonRequest::LiveRenewContinuousJog { lease_id: 42 },
        });
        assert!(
            renew_err.is_err(),
            "LiveRenewContinuousJog must return Err instead of silent Ack on rejection"
        );
    }

    #[test]
    fn pause_zero_triggers_operator_pause_in_simulation_matching_live_semantics() {
        use crate::engine::SimulationEngine;
        use fabsbp_core::Point3Mm;
        use fabsbp_sbp::compile_sbp;

        let daemon = MachineDaemon::new_offline();
        let profile = daemon.sim.engine.profile().clone();
        let src =
            "SA\nVD,,,1\n&PWZorigin = Table Surface\n&PWSafeZ = 20\nJZ,20\nPAUSE 0\nPAUSE 2\nEND\n";
        let plan = compile_sbp("pause-zero.sbp", src).expect("compiles");
        let mut engine = SimulationEngine::new(profile);
        engine.load_job("pause-zero", plan, None).expect("load");
        engine.simulate_machine_homing_xy();
        engine.set_work_origin_xy(Point3Mm {
            x: 10.0,
            y: 10.0,
            z: 0.0,
        });
        engine.set_z_reference(
            fabsbp_core::ZReferenceSurface::Spoilboard,
            fabsbp_core::ZEstablishmentMethod::MotorizedZPlate,
        );
        engine.confirm_tool_and_fixture();
        engine.start_job(None).expect("start");

        let outcomes = engine.run_until_stop(20).expect("run until PAUSE 0");
        assert!(
            outcomes
                .last()
                .is_some_and(|o| o.lifecycle == ExecutionLifecycle::PauseConfirmed),
            "PAUSE 0 must pause execution in simulation just like live LEVEL 6"
        );

        engine.resume_job().expect("resume past PAUSE 0");
        let after = engine.run_until_stop(20).expect("finish past PAUSE 2");
        assert!(
            after
                .last()
                .is_some_and(|o| o.lifecycle == ExecutionLifecycle::Completed),
            "PAUSE 2 (positive dwell) must complete without stopping for operator pause"
        );
    }

    #[test]
    fn consecutive_sim_and_live_jobs_preserve_separate_exclusive_journals_readable_for_recovery() {
        use crate::live_bridge::{spawn_live_journal_writer, LiveJournalState};
        use fabsbp_journal::{load_journal, plan_recovery, FailureClass};
        use fabsbp_protocol::live_dry_run::LiveJobEvent;
        use std::path::Path;
        use std::sync::{mpsc, Arc, Mutex};

        let dir = std::env::temp_dir().join(format!("fabsbp-aud010-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create temp journal dir");

        // 1. Consecutive SimSession loads never overwrite/truncate the previous journal.
        let mut daemon = MachineDaemon::new_offline();
        daemon.sim.journals_dir.clone_from(&dir);
        let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/fixtures/sbp/synthetic/01-contour-metrique.sbp");
        let fixture_str = fixture.to_string_lossy().into_owned();

        daemon
            .sim
            .load_sbp_file(&fixture_str)
            .expect("first sim load");
        let first_path = daemon.sim.journal_path.clone();
        daemon
            .sim
            .load_sbp_file(&fixture_str)
            .expect("second sim load");
        let second_path = daemon.sim.journal_path.clone();

        assert_ne!(
            first_path, second_path,
            "consecutive jobs must allocate distinct journal files"
        );
        assert!(first_path.exists());
        assert!(second_path.exists());
        let first_replay = load_journal(&first_path).expect("first sim journal readable");
        let second_replay = load_journal(&second_path).expect("second sim journal readable");
        assert_eq!(first_replay.identity.job_id, "01-contour-metrique.sbp");
        assert_eq!(second_replay.identity.job_id, "01-contour-metrique.sbp");

        // 2. Worker-driven journal writer records transitions WITHOUT any UI polling (`overlay_snapshot`).
        let plan = daemon.sim.engine.plan().expect("plan loaded").clone();
        let profile = daemon.sim.engine.profile().clone();
        let journal = Arc::new(Mutex::new(LiveJournalState::new(dir.clone())));
        let (tx, rx) = mpsc::channel();
        let writer = spawn_live_journal_writer(Arc::clone(&journal), rx).expect("spawn writer");

        let live_path = journal
            .lock()
            .unwrap()
            .start_job_with_contour(
                10,
                &plan,
                &profile,
                HardwareAuthorityLevel::Level6AutomatedNonCuttingJob,
                fabsbp_protocol::motion_planner::ContourConfig {
                    mode: fabsbp_protocol::motion_planner::ContourMode::Blended {
                        max_deviation_mm: 0.1,
                    },
                    arc_chord_tolerance_mm: 0.04,
                    envelope_mm: None,
                },
            )
            .expect("start live journal run 10");
        assert_eq!(journal.lock().unwrap().last_path(), Some(&live_path));

        tx.send(LiveJobEvent::Started { run_id: 10 }).unwrap();
        tx.send(LiveJobEvent::EventConfirmed {
            run_id: 10,
            completed_count: 3,
        })
        .unwrap();
        // Stale/foreign run_id events must NEVER close or alter run 10!
        tx.send(LiveJobEvent::Completed {
            run_id: 9,
            total_events: plan.events.len(),
        })
        .unwrap();
        tx.send(LiveJobEvent::PauseConfirmed { run_id: 10 })
            .unwrap();
        drop(tx);
        writer.join().expect("writer drains cleanly");

        assert_eq!(
            journal.lock().unwrap().active_run_id(),
            Some(10),
            "foreign run_id Completed must not close run 10"
        );
        let live_replay = load_journal(&live_path).expect("live journal replays cleanly");
        assert_eq!(
            live_replay.identity.contour_mode.as_deref(),
            Some("blended")
        );
        assert_eq!(live_replay.identity.contour_tolerance_um, Some(100));
        assert_eq!(live_replay.identity.arc_chord_tolerance_um, Some(40));
        assert_eq!(live_replay.last_confirmed_event, Some(plan.events[2].id));
        assert!(live_replay.paused_cleanly);
        assert!(!live_replay.completed);

        let rec = plan_recovery(
            &plan,
            &live_replay.identity,
            &live_replay,
            FailureClass::HostUsbDisconnect,
            &fabsbp_core::MachineState::default(),
            2.0,
        )
        .expect("live journal reconciles directly into RecoveryPlan");
        assert_eq!(rec.last_confirmed_event, Some(plan.events[2].id));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn live_journal_write_failure_preserves_cursor_and_surfaces_error() {
        use crate::live_bridge::LiveJournalState;
        use fabsbp_journal::{load_journal, JournalRecordKind};
        use fabsbp_protocol::live_dry_run::LiveJobEvent;
        use std::path::Path;

        let dir = std::env::temp_dir().join(format!("fabsbp-aud021-fail-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create temp dir");

        let mut daemon = MachineDaemon::new_offline();
        daemon.sim.journals_dir.clone_from(&dir);
        let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/fixtures/sbp/synthetic/01-contour-metrique.sbp");
        daemon
            .sim
            .load_sbp_file(&fixture.to_string_lossy())
            .expect("load fixture");
        let plan = daemon.sim.engine.plan().expect("plan").clone();
        let profile = daemon.sim.engine.profile().clone();

        let mut failing = LiveJournalState::new(dir.clone());
        let fail_path = failing
            .start_job(
                11,
                &plan,
                &profile,
                HardwareAuthorityLevel::Level6AutomatedNonCuttingJob,
            )
            .expect("start run 11");
        failing.apply_worker_event(&LiveJobEvent::EventConfirmed {
            run_id: 11,
            completed_count: 1,
        });
        assert_eq!(failing.recorded_completed_count(), 1);
        failing.fail_next_append = true;
        failing.apply_worker_event(&LiveJobEvent::EventConfirmed {
            run_id: 11,
            completed_count: 3,
        });
        assert_eq!(
            failing.recorded_completed_count(),
            1,
            "durable cursor must not advance past a failed journal append"
        );
        assert!(failing.last_error().is_some());
        let fail_replay = load_journal(&fail_path).expect("partial journal stays readable");
        assert_eq!(fail_replay.last_confirmed_event, Some(plan.events[0].id));
        assert!(failing.record(JournalRecordKind::PauseRequested, true));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn ipc_rejects_oversized_request_and_refuses_unlinking_non_socket_file() {
        use crate::ipc_unix::{
            probe_unix_socket, serve_unix_socket, UnixSocketProbe, MAX_IPC_REQUEST_BYTES,
        };
        use std::io::{BufRead, BufReader, Write};
        use std::os::unix::net::UnixStream;
        use std::sync::atomic::{AtomicBool, Ordering};
        use std::sync::{Arc, Mutex};

        // 1. Non-socket path must NEVER be unlinked by serve_unix_socket!
        let decoy = std::env::temp_dir().join(format!("fabsbp-decoy-{}.txt", std::process::id()));
        std::fs::write(&decoy, b"keep-me").expect("write decoy");
        assert!(matches!(
            probe_unix_socket(&decoy),
            UnixSocketProbe::UnsafeOrError(_)
        ));
        let daemon_ref = Arc::new(Mutex::new(MachineDaemon::new_offline()));
        let stop = Arc::new(AtomicBool::new(false));
        assert!(serve_unix_socket(&decoy, &daemon_ref, &stop).is_err());
        assert!(decoy.exists(), "regular file must not be deleted");
        let _ = std::fs::remove_file(&decoy);

        // 2. Oversized NDJSON request (> 1 MiB) is rejected cleanly with PAYLOAD_TOO_LARGE.
        let sock = std::env::temp_dir().join(format!("fabsbp-aud013-{}.sock", std::process::id()));
        let _ = std::fs::remove_file(&sock);
        let server_sock = sock.clone();
        let server_daemon = Arc::clone(&daemon_ref);
        let server_stop = Arc::clone(&stop);
        let handle = std::thread::spawn(move || {
            let _ = serve_unix_socket(&server_sock, &server_daemon, &server_stop);
        });
        let mut stream = None;
        for _ in 0..40 {
            if let Ok(s) = UnixStream::connect(&sock) {
                stream = Some(s);
                break;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        let mut stream = stream.expect("connect to test socket");
        let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
        let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
        let huge = vec![b'a'; MAX_IPC_REQUEST_BYTES + 128];
        let _ = stream.write_all(&huge);
        let _ = stream.write_all(b"\n");
        let _ = stream.flush();

        let mut reader = BufReader::new(stream);
        let mut resp_line = String::new();
        reader
            .read_line(&mut resp_line)
            .expect("read error response");
        let resp: DaemonResponse = serde_json::from_str(resp_line.trim()).expect("valid json");
        assert!(matches!(
            resp,
            DaemonResponse::Error { ref code, .. } if code == "PAYLOAD_TOO_LARGE"
        ));

        stop.store(true, Ordering::Relaxed);
        let _ = handle.join();
        let _ = std::fs::remove_file(&sock);
    }

    #[test]
    fn load_sbp_file_reports_first_compile_error_details() {
        let dir = std::env::temp_dir().join(format!("fabsbp-aud013-sbp-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create dir");
        let bad_sbp = dir.join("bad.sbp");
        std::fs::write(&bad_sbp, "SA\nUNKNOWN_CMD,1,2\n").expect("write bad sbp");

        let mut daemon = MachineDaemon::new_offline();
        let err = daemon
            .sim
            .load_sbp_file(&bad_sbp.to_string_lossy())
            .unwrap_err()
            .to_string();
        assert!(
            err.contains("ligne 2"),
            "compile error message must surface the offending line number, got: {err}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn z_reference_invalidation_cannot_be_resurrected_by_previous_probe_and_preserves_xy() {
        use crate::live_bridge::resolve_live_z_state;
        use fabsbp_core::{
            Axis, MachineState, TrustLevel, ZEstablishmentMethod, ZReferenceSurface,
        };

        let mut ms = MachineState::default();
        ms.homed_axes.insert(Axis::X, TrustLevel::Trusted);
        ms.homed_axes.insert(Axis::Y, TrustLevel::Trusted);
        ms.xy_work_origin_trust = TrustLevel::Trusted;

        // 1. Matching probe op_id establishes Trusted Z on Spoilboard.
        let (trust, surface, method, active) =
            resolve_live_z_state(&ms, Some((7, ZReferenceSurface::Spoilboard)), true, Some(7));
        assert_eq!(trust, TrustLevel::Trusted);
        assert_eq!(surface, Some(ZReferenceSurface::Spoilboard));
        assert_eq!(method, Some(ZEstablishmentMethod::MotorizedZPlate));
        assert!(active);

        // 2. Subsequent failed manual Z0 invalidates Z and clears pending_z_probe:
        //    even if an old tel.z_probe_completed=true lingered, Z MUST stay Invalidated while XY stays intact!
        ms.z_reference_trust = TrustLevel::Invalidated {
            reason: "échec 0x81".to_owned(),
        };
        let (trust_after, _, _, active_after) = resolve_live_z_state(&ms, None, true, Some(7));
        assert!(matches!(trust_after, TrustLevel::Invalidated { .. }));
        assert!(!active_after);
        assert_eq!(ms.xy_work_origin_trust, TrustLevel::Trusted);

        // 3. Starting a new probe (op_id=8) for StockTop before worker completes must NOT
        //    misattribute old probe op_id=7 as a Trusted StockTop confirmation!
        let (trust_mismatch, _, _, active_mismatch) =
            resolve_live_z_state(&ms, Some((8, ZReferenceSurface::StockTop)), true, Some(7));
        assert!(matches!(trust_mismatch, TrustLevel::Invalidated { .. }));
        assert!(!active_mismatch);
    }

    #[test]
    fn save_profile_and_shutdown_respect_active_and_paused_job_guards() {
        let dir = std::env::temp_dir().join(format!("fabsbp-aud022-prof-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create profiles dir");
        let fixture_prof = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../profiles/shopbot-prs-atelier.toml");
        std::fs::copy(&fixture_prof, dir.join("shopbot-prs-atelier.toml")).expect("copy profile");

        let mut daemon = MachineDaemon::new_offline_with_profiles_dir(dir.clone());
        let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/fixtures/sbp/synthetic/01-contour-metrique.sbp");
        daemon
            .sim
            .load_sbp_file(&fixture.to_string_lossy())
            .expect("load sbp");
        daemon.sim.engine.simulate_machine_homing_xy();
        daemon.sim.engine.set_work_origin_xy(fabsbp_core::Point3Mm {
            x: 5.0,
            y: 5.0,
            z: 0.0,
        });
        daemon.sim.engine.set_z_reference(
            fabsbp_core::ZReferenceSurface::StockTop,
            fabsbp_core::ZEstablishmentMethod::MotorizedZPlate,
        );
        daemon.sim.engine.confirm_tool_and_fixture();
        daemon.sim.dust_active = true;
        daemon
            .sim
            .set_job_override(Some(fabsbp_profile::JobSetupOverride {
                required_z_surface: Some(fabsbp_core::ZReferenceSurface::StockTop),
                required_z_method: None,
                require_dust_extraction_ready: None,
                required_homing_axes: None,
            }));
        daemon
            .handle_request(&DaemonRequestEnvelope {
                protocol_version: IPC_PROTOCOL_VERSION,
                request_id: 1,
                payload: DaemonRequest::SimStartJob,
            })
            .expect("start");
        daemon
            .handle_request(&DaemonRequestEnvelope {
                protocol_version: IPC_PROTOCOL_VERSION,
                request_id: 2,
                payload: DaemonRequest::SimRequestPause,
            })
            .expect("pause");

        // Shutdown must be refused while Paused (even though nothing is physically moving!).
        assert!(!daemon.is_idle_for_shutdown());

        // Saving the ACTIVE profile ID with `activate: false` must be rejected while Paused!
        let active_prof = daemon.sim.engine.profile().clone();
        let err_active = daemon.handle_request(&DaemonRequestEnvelope {
            protocol_version: IPC_PROTOCOL_VERSION,
            request_id: 3,
            payload: DaemonRequest::SaveProfile {
                profile: Box::new(active_prof.clone()),
                create_new: false,
                activate: false,
            },
        });
        assert!(
            err_active.is_err(),
            "SaveProfile with active profile ID must be rejected even when activate=false"
        );

        // Editing/creating an INACTIVE profile with `activate: false` stays allowed.
        let mut other_prof = active_prof;
        other_prof.id = "shopbot-other-bench".to_owned();
        other_prof.name = "Autre banc".to_owned();
        let ok_inactive = daemon.handle_request(&DaemonRequestEnvelope {
            protocol_version: IPC_PROTOCOL_VERSION,
            request_id: 4,
            payload: DaemonRequest::SaveProfile {
                profile: Box::new(other_prof),
                create_new: true,
                activate: false,
            },
        });
        assert!(
            ok_inactive.is_ok(),
            "saving an unrelated inactive profile must stay allowed"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn ipc_v2_returns_explicit_protocol_mismatch_and_handles_concurrent_clients() {
        use crate::ipc_unix::{send_unix_request, serve_unix_socket};
        use std::os::unix::net::UnixStream;
        use std::sync::atomic::{AtomicBool, Ordering};

        let sock = std::env::temp_dir().join(format!("fabsbp-aud024-{}.sock", std::process::id()));
        let _ = std::fs::remove_file(&sock);
        let daemon = Arc::new(Mutex::new(MachineDaemon::new_offline()));
        let stop = Arc::new(AtomicBool::new(false));
        let server_sock = sock.clone();
        let server_daemon = Arc::clone(&daemon);
        let server_stop = Arc::clone(&stop);
        let handle = std::thread::spawn(move || {
            let _ = serve_unix_socket(&server_sock, &server_daemon, &server_stop);
        });
        let mut idle_client = None;
        for _ in 0..40 {
            if let Ok(s) = UnixStream::connect(&sock) {
                idle_client = Some(s);
                break;
            }
            std::thread::sleep(Duration::from_millis(25));
        }

        // 1. Open a slow/idle client connection and keep it open without sending a newline.
        let _idle_client = idle_client.expect("connect idle client");

        // 2. While client 1 holds its connection open, client 2 gets an immediate Pong (concurrent!).
        let pong = send_unix_request(
            &sock,
            &DaemonRequestEnvelope {
                protocol_version: IPC_PROTOCOL_VERSION,
                request_id: 1,
                payload: DaemonRequest::Ping,
            },
        )
        .expect("concurrent ping must succeed");
        assert!(matches!(
            pong,
            DaemonResponse::Pong {
                protocol_version: IPC_PROTOCOL_VERSION,
                ..
            }
        ));

        // 3. A legacy v1 client receives an explicit UNSUPPORTED_PROTOCOL_VERSION error code.
        let old_resp = send_unix_request(
            &sock,
            &DaemonRequestEnvelope {
                protocol_version: 1,
                request_id: 2,
                payload: DaemonRequest::Ping,
            },
        )
        .expect("v1 request returns structured error");
        assert!(matches!(
            old_resp,
            DaemonResponse::Error { ref code, .. } if code == "UNSUPPORTED_PROTOCOL_VERSION"
        ));

        stop.store(true, Ordering::Relaxed);
        let _ = handle.join();
        let _ = std::fs::remove_file(&sock);
    }

    #[cfg(unix)]
    #[test]
    fn stop_fast_path_fires_once_while_daemon_locked_and_second_stop_arms_retract_halt() {
        use crate::ipc_unix::{send_unix_request, serve_unix_socket};
        use fabsbp_protocol::live_manual::{JogLeaseState, LiveStopHandle, WorkerArbitration};
        use std::sync::atomic::{AtomicBool, Ordering};

        let sock = std::env::temp_dir().join(format!("fabsbp-aud101-{}.sock", std::process::id()));
        let _ = std::fs::remove_file(&sock);

        let daemon = Arc::new(Mutex::new(MachineDaemon::new_offline()));
        let stop_flag = Arc::new(AtomicBool::new(false));
        let retract_stop_flag = Arc::new(AtomicBool::new(false));
        let arb = Arc::new(Mutex::new(WorkerArbitration::default()));
        let lease = Arc::new(Mutex::new(JogLeaseState::default()));
        let job_op = arb.lock().unwrap().try_admit(true).expect("admit job");

        // Install the observable LiveStopHandle into the daemon's stop registry.
        {
            let guard = daemon.lock().unwrap();
            let reg = guard.live_stop_registry();
            *reg.lock().unwrap() = Some(LiveStopHandle::from_parts(
                Arc::clone(&stop_flag),
                Arc::clone(&retract_stop_flag),
                Arc::clone(&arb),
                Arc::clone(&lease),
            ));
        }

        let server_stop = Arc::new(AtomicBool::new(false));
        let server_sock = sock.clone();
        let server_daemon = Arc::clone(&daemon);
        let server_stop_ref = Arc::clone(&server_stop);
        let handle = std::thread::spawn(move || {
            let _ = serve_unix_socket(&server_sock, &server_daemon, &server_stop_ref);
        });
        for _ in 0..40 {
            if sock.exists() {
                break;
            }
            std::thread::sleep(Duration::from_millis(25));
        }

        // Hold the main daemon mutex (simulating a slow `.sbp` import!) while Stop #1 arrives.
        let held_guard = daemon.lock().unwrap();
        let client_sock = sock.clone();
        let stop1_thread = std::thread::spawn(move || {
            send_unix_request(
                &client_sock,
                &DaemonRequestEnvelope {
                    protocol_version: IPC_PROTOCOL_VERSION,
                    request_id: 1,
                    payload: DaemonRequest::LiveStopMotion,
                },
            )
        });

        // Verify Stop #1 reaches the worker BEFORE `held_guard` is released!
        let mut fired_while_locked = false;
        for _ in 0..80 {
            if stop_flag.load(Ordering::SeqCst) {
                fired_while_locked = true;
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(
            fired_while_locked,
            "Stop must reach LiveStopHandle even while daemon mutex is held"
        );
        assert!(
            !retract_stop_flag.load(Ordering::SeqCst),
            "1st Stop MUST NOT arm second-stop retract halt (`AUD-101`)"
        );
        assert!(arb.lock().unwrap().is_cancelled(job_op));

        // Release mutex and let Stop #1 finish normal response handling: still MUST NOT arm retract halt!
        drop(held_guard);
        let resp1 = stop1_thread.join().expect("thread").expect("ipc ok");
        assert!(matches!(resp1, DaemonResponse::Snapshot(_)));
        assert!(
            !retract_stop_flag.load(Ordering::SeqCst),
            "1st Stop completing handle_request MUST NOT trigger a second stop signal (`AUD-101`)"
        );

        // Now send a genuinely distinct 2nd Stop: THIS must arm `abort_retract_stop_flag`!
        let resp2 = send_unix_request(
            &sock,
            &DaemonRequestEnvelope {
                protocol_version: IPC_PROTOCOL_VERSION,
                request_id: 2,
                payload: DaemonRequest::LiveStopMotion,
            },
        )
        .expect("2nd stop ok");
        assert!(matches!(resp2, DaemonResponse::Snapshot(_)));
        assert!(
            retract_stop_flag.load(Ordering::SeqCst),
            "2nd distinct Stop MUST arm retract halt"
        );

        server_stop.store(true, Ordering::Relaxed);
        let _ = handle.join();
        let _ = std::fs::remove_file(&sock);
    }

    #[test]
    fn setting_single_x0_or_y0_tracks_axes_independently_and_preserves_recalibration() {
        let mut daemon = MachineDaemon::new_offline();

        // Cold state: neither X0 nor Y0 is trusted.
        let s0 = daemon.snapshot();
        assert_eq!(
            s0.machine_state.x_work_origin_trust,
            fabsbp_core::TrustLevel::Unknown
        );
        assert_eq!(
            s0.machine_state.y_work_origin_trust,
            fabsbp_core::TrustLevel::Unknown
        );
        assert_eq!(
            s0.machine_state.xy_work_origin_trust,
            fabsbp_core::TrustLevel::Unknown
        );

        // Setting X0 alone must trust ONLY X and leave Y & combined XY Unknown (`AUD-103`).
        daemon
            .handle_request(&DaemonRequestEnvelope {
                protocol_version: IPC_PROTOCOL_VERSION,
                request_id: 1,
                payload: DaemonRequest::SimSetWorkOriginAxis {
                    axis: "x".to_owned(),
                    position_mm: 25.0,
                },
            })
            .expect("set X0");
        let s1 = daemon.snapshot();
        assert_eq!(
            s1.machine_state.x_work_origin_trust,
            fabsbp_core::TrustLevel::Trusted
        );
        assert_eq!(
            s1.machine_state.y_work_origin_trust,
            fabsbp_core::TrustLevel::Unknown
        );
        assert_eq!(
            s1.machine_state.xy_work_origin_trust,
            fabsbp_core::TrustLevel::Unknown
        );

        // Now setting Y0 establishes full XY trust!
        daemon
            .handle_request(&DaemonRequestEnvelope {
                protocol_version: IPC_PROTOCOL_VERSION,
                request_id: 2,
                payload: DaemonRequest::SimSetWorkOriginAxis {
                    axis: "y".to_owned(),
                    position_mm: 40.0,
                },
            })
            .expect("set Y0");
        let s2 = daemon.snapshot();
        assert_eq!(
            s2.machine_state.x_work_origin_trust,
            fabsbp_core::TrustLevel::Trusted
        );
        assert_eq!(
            s2.machine_state.y_work_origin_trust,
            fabsbp_core::TrustLevel::Trusted
        );
        assert_eq!(
            s2.machine_state.xy_work_origin_trust,
            fabsbp_core::TrustLevel::Trusted
        );

        // Recalibrating X0 alone on an already-established XY origin preserves Y0 trust!
        daemon
            .handle_request(&DaemonRequestEnvelope {
                protocol_version: IPC_PROTOCOL_VERSION,
                request_id: 3,
                payload: DaemonRequest::SimSetWorkOriginAxis {
                    axis: "x".to_owned(),
                    position_mm: 30.0,
                },
            })
            .expect("recalibrate X0");
        let s3 = daemon.snapshot();
        assert_eq!(
            s3.machine_state.xy_work_origin_trust,
            fabsbp_core::TrustLevel::Trusted
        );
        let tel = s3.engine_telemetry.expect("telemetry");
        assert!((tel.work_origin_machine_mm.x - 30.0).abs() < 1e-6);
        assert!((tel.work_origin_machine_mm.y - 40.0).abs() < 1e-6);
    }

    #[test]
    fn rapid_consecutive_live_runs_flush_first_journal_completion_even_after_second_starts() {
        use crate::live_bridge::LiveJournalState;
        use fabsbp_journal::load_journal;
        use fabsbp_protocol::live_dry_run::LiveJobEvent;
        use std::path::Path;

        let dir = std::env::temp_dir().join(format!("fabsbp-aud104-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create temp dir");

        let mut daemon = MachineDaemon::new_offline();
        let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/fixtures/sbp/synthetic/01-contour-metrique.sbp");
        daemon
            .sim
            .load_sbp_file(&fixture.to_string_lossy())
            .expect("load fixture");
        let plan = daemon.sim.engine.plan().expect("plan").clone();
        let profile = daemon.sim.engine.profile().clone();

        let mut state = LiveJournalState::new(dir.clone());
        let path_a = state
            .start_job(
                100,
                &plan,
                &profile,
                HardwareAuthorityLevel::Level6AutomatedNonCuttingJob,
            )
            .expect("start A");
        // Simulate slow writer: job B opens BEFORE job A's Completed event is consumed (`AUD-104`)!
        let path_b = state
            .start_job(
                101,
                &plan,
                &profile,
                HardwareAuthorityLevel::Level6AutomatedNonCuttingJob,
            )
            .expect("start B");

        state.apply_worker_event(&LiveJobEvent::Completed {
            run_id: 100,
            total_events: plan.events.len(),
        });
        state.apply_worker_event(&LiveJobEvent::Completed {
            run_id: 101,
            total_events: plan.events.len(),
        });

        let replay_a = load_journal(&path_a).expect("A readable");
        let replay_b = load_journal(&path_b).expect("B readable");
        assert!(
            replay_a.completed,
            "run A journal MUST record JobCompleted even when run B opened beforehand (`AUD-104`)"
        );
        assert!(replay_b.completed, "run B journal must record JobCompleted");
        assert_eq!(state.active_run_id(), None);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn loading_second_file_resets_live_overlay_while_active_reconnect_keeps_progress() {
        use crate::live_bridge::live_job_matches_loaded_plan;
        use fabsbp_protocol::live_dry_run::LiveJobPhase;

        // Completed job A must NOT contaminate newly loaded file B (`AUD-107`).
        assert!(!live_job_matches_loaded_plan(
            LiveJobPhase::Completed,
            Some("sha-job-a"),
            Some("sha-job-b"),
        ));
        // Completed job A stays shown when A is still the loaded file.
        assert!(live_job_matches_loaded_plan(
            LiveJobPhase::Completed,
            Some("sha-job-a"),
            Some("sha-job-a"),
        ));
        // Reconnecting to an active Running or Paused job A always preserves its progress.
        assert!(live_job_matches_loaded_plan(
            LiveJobPhase::Running,
            Some("sha-job-a"),
            None,
        ));
        assert!(live_job_matches_loaded_plan(
            LiveJobPhase::Paused,
            Some("sha-job-a"),
            Some("sha-job-a"),
        ));
    }
}
