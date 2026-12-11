//! Persistent `LEVEL 5 — MANUAL MOTION` ShopBot V2xx USB driver (`M12.1` / `R-016`).
//!
//! Safety guarantees enforced by construction:
//! - Requires `HardwareAuthorityLevel::Level5ManualMotion` via `ensure_authority` before
//!   opening any USB device (fails closed with `ProtocolError::AuthorityDenied`).
//! - Structurally **impossible** to emit `0xF0` digital output writes or any Modbus spindle
//!   command; aborts and flags an error immediately if `ST50.outputs_low != 0x00`.
//! - Runs USB I/O on a dedicated background thread so `stop_motion()` sets an `AtomicBool`
//!   in nanoseconds without blocking on IPC locks, injecting a clean `0x78` deceleration
//!   block within `< 150 ms` on button release, `window.blur`, `Stop`, or `IN4` Stop.
//! - Every generated `192 B` block passes `verify_motion_block` before hitting USB, and
//!   all finite moves cross-check exact `±0` step fidelity via `decode_step_stream`.

use crate::live_constrained_motion::ConstrainedAxis;
use crate::live_dry_run::{
    execute_dry_run_job, DryRunControls, LiveDryRunJob, LiveJobEvent, LiveJobPhase, PauseAction,
};
use crate::live_readonly::{
    find_unique_device, sanitize_ascii, Cp210xReadOnlyLink, DiscoveredShopBotUsb, ShopBotUsbRole,
    SleepInhibitor, V2xxByteLink, IO_TIMEOUT,
};
use crate::live_spindle::{LiveUsbSpindlePort, SpindleRpmPort};
use crate::stepgen::{
    compute_timer_reload, steps_to_mm, STEPS_PER_MM_XY, STEPS_PER_MM_Z, V2XX_CUT_BLOCK_LEN,
    V2XX_PROBE_BLOCK_LEN,
};
use crate::v2xx::{
    decode_step_stream, frame_motion_block, input_bits, verify_motion_block, V2xxControlCommand,
    V2xxMotionAck6, V2xxStatus50, V2XX_FIRMWARE_222,
};
use crate::{ensure_authority, ControllerTransport, ProtocolError};
use fabsbp_core::{HardwareAuthorityLevel, Point3Mm};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU16, AtomicU64, AtomicU8, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Gentle start/stop step rate (`mm/s`), gentler than SB3's own `10.3 mm/s` XY start.
pub const MANUAL_START_SPEED_MM_S: f64 = 8.0;
/// Minimum speed (`mm/s`) encodable within the V2xx 16-bit step timer without overflow (`INT-AUDIT-02.3`).
pub const V2XX_MIN_ENCODABLE_SPEED_MM_S: f64 = 3.5;
/// Shorter USB read timeout during continuous jog so a stalled read cannot mask the 450 ms lease expiry.
const CONTINUOUS_JOG_IO_TIMEOUT: Duration = Duration::from_millis(250);
/// Hard ceiling for manual XY speed in `M12.1` (`mm/s`, matching SB3's `88.9 mm/s` jog).
pub const MANUAL_MAX_SPEED_XY_MM_S: f64 = 90.0;
/// Hard ceiling for manual Z speed in `M12.1` (`mm/s`, ~52% of `max_jog_z = 76.2 mm/s`).
pub const MANUAL_MAX_SPEED_Z_MM_S: f64 = 40.0;
/// Crisp, zero-lost-step manual acceleration/deceleration (`mm/s²`).
const MANUAL_ACCEL_MM_S2: f64 = 350.0;
/// Timeout waiting for the V2xx unsolicited completion `50 B ST50` after `0x78`.
const COMPLETION_ST50_TIMEOUT: Duration = Duration::from_secs(12);
/// Idle `0xE0` status polling interval (`~10 Hz`).
const IDLE_POLL_INTERVAL: Duration = Duration::from_millis(100);

/// Descriptor implementing `ControllerTransport` for `M12.1` (`LEVEL 5`).
#[derive(Debug, Default, Clone, Copy)]
pub struct LiveManualV2xxTransport;

impl ControllerTransport for LiveManualV2xxTransport {
    fn transport_name(&self) -> &'static str {
        "nusb-cp210x-live-manual-l5"
    }

    fn max_authority(&self) -> HardwareAuthorityLevel {
        HardwareAuthorityLevel::Level5ManualMotion
    }
}

/// Honest provenance of the currently displayed tool position (`AUD-007` / `ADR-0002`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PositionProvenance {
    #[default]
    Unknown,
    Simulated,
    QueueProjected,
    ControllerSt50,
}

/// Honest confirmation status of digital outputs / spindle disarm (`AUD-001`, `AUD-003`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OutputsDisarmState {
    /// `ST50[49] == 0x00` confirmed by controller readback.
    #[default]
    ConfirmedOff,
    /// One or more digital outputs (`ST50[49] != 0x00`) are commanded active.
    Active,
    /// Disarm (`0xF0 00 00`) has been requested and awaits `ST50` confirmation.
    Disarming,
    /// Disarm failed, timed out, or communication was lost before `ST50[49] == 0x00` confirmation.
    UnconfirmedUnknown,
}

/// Live telemetry snapshot continuously maintained by the background V2xx worker thread.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LiveV2xxTelemetry {
    pub connected: bool,
    pub device: DiscoveredShopBotUsb,
    pub identity_ascii: String,
    pub firmware_version: u8,
    pub axis_steps: [i32; 3],
    pub last_st50_axis_steps: [i32; 3],
    pub position_mm: Point3Mm,
    pub position_provenance: PositionProvenance,
    pub inputs_low: u8,
    pub inputs_high: u8,
    pub outputs_low: u8,
    /// Explicit disarm confirmation truth for digital outputs (`AUD-001`, `AUD-003`).
    #[serde(default)]
    pub outputs_disarm_state: OutputsDisarmState,
    pub in1_z_plate: bool,
    pub in2_x_prox: bool,
    pub in3_y_prox: bool,
    pub in4_stop: bool,
    pub moving: bool,
    pub continuous_axis: Option<(ConstrainedAxis, i8)>,
    pub active_operation: Option<String>,
    pub homing_xy_completed: bool,
    pub homing_xy_repeatability_mm: Option<[f64; 2]>,
    pub z_probe_completed: bool,
    /// Exact operation ID (`op_id`) that produced `z_probe_completed == true` (`INT-AUDIT-02.2`).
    pub z_probe_completed_op_id: Option<u64>,
    pub z_probe_repeatability_mm: Option<f64>,
    pub z_probe_plate_reminder: bool,
    pub job_run_id: Option<u64>,
    /// Compiled plan SHA-256 of the live job this telemetry belongs to (`AUD-107`).
    pub job_plan_sha256: Option<String>,
    pub job_phase: LiveJobPhase,
    /// `true` once a manual jog has occurred during a confirmed `LEVEL 6` pause (`M14`).
    pub pause_manual_jog_occurred: bool,
    /// `true` once controlled re-entry (`SafeZ -> paused XY`) has been verified by `ST50` (`M14`).
    pub pause_reentry_verified: bool,
    /// Exact paused machine pose in steps to restore before resuming (`M14`).
    pub paused_pose_steps: Option<[i32; 3]>,
    /// Preview-only event progress estimated from `ACK6` queue slots (NEVER written as durable confirmation).
    pub job_projected_events: usize,
    /// Physically confirmed event count (`ST50` idle / completed step boundaries only).
    pub job_confirmed_events: usize,
    pub job_total_events: usize,
    pub job_planned_duration_s: f64,
    pub job_elapsed_active_s: f64,
    pub job_paused_s: f64,
    pub feed_override_pct: u16,
    /// Confirmed spindle RPM read back from `COM7` Modbus (`0x0023`, NEVER fabricated).
    pub spindle_rpm_confirmed: Option<u16>,
    /// Epoch timestamp (`ms`) when `spindle_rpm_confirmed` was last read back on `COM7` (`R-028`).
    #[serde(default)]
    pub spindle_rpm_observed_epoch_ms: Option<u64>,
    /// Last observed raw 50-byte `ST50` frame in uppercase hex (`R-028`, zero extra USB I/O).
    #[serde(default)]
    pub last_st50_raw_hex: Option<String>,
    /// Epoch timestamp (`ms`) when `last_st50_raw_hex` was observed (`R-028`).
    #[serde(default)]
    pub last_st50_observed_epoch_ms: Option<u64>,
    #[serde(default)]
    pub last_st50_stream_summary: Option<[u8; 3]>,
    #[serde(default)]
    pub last_st50_analog_raw: Option<[u16; 2]>,
    #[serde(default)]
    pub last_st50_total_steps_mod65536: Option<u16>,
    /// Last known free slot count (`0..=8`) of the 8-slot V2xx hardware ring buffer (`R-028`).
    #[serde(default)]
    pub last_buffer_free_slots: Option<u8>,
    /// Source of the observed free slot count (`"controller_ack6"` when available).
    #[serde(default)]
    pub last_buffer_source: Option<String>,
    #[serde(default)]
    pub last_buffer_observed_epoch_ms: Option<u64>,
    pub blocks_buffered_total: u64,
    pub blocks_confirmed_total: u64,
    pub inhibited_outputs_count: u64,
    pub sleep_inhibitor_active: bool,
    pub poll_count: u64,
    pub last_error: Option<String>,
}

pub(crate) fn now_epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

impl LiveV2xxTelemetry {
    /// True when the output mirror reads zero and the disarm is confirmed.
    #[must_use]
    pub fn outputs_confirmed_off(&self) -> bool {
        self.outputs_disarm_state == OutputsDisarmState::ConfirmedOff && self.outputs_low == 0
    }

    pub(crate) fn apply_st50(&mut self, st: &V2xxStatus50) {
        let now_ms = now_epoch_ms();
        self.firmware_version = st.firmware_version;
        self.axis_steps = st.axis_steps;
        self.last_st50_axis_steps = st.axis_steps;
        self.position_mm = steps_to_mm(st.axis_steps);
        self.position_provenance = PositionProvenance::ControllerSt50;
        self.inputs_low = st.inputs_low;
        self.inputs_high = st.inputs_high;
        self.outputs_low = st.outputs_low;
        self.outputs_disarm_state = if st.outputs_low == 0 {
            OutputsDisarmState::ConfirmedOff
        } else {
            OutputsDisarmState::Active
        };
        self.in1_z_plate = st.in1_z_plate_high();
        self.in2_x_prox = st.in2_x_prox_triggered();
        self.in3_y_prox = st.in3_y_prox_triggered();
        self.in4_stop = st.in4_stop_triggered();
        if let Some(ref hex) = st.raw_hex {
            self.last_st50_raw_hex = Some(hex.clone());
            self.last_st50_observed_epoch_ms = Some(now_ms);
            self.last_st50_stream_summary = Some(st.stream_summary);
            self.last_st50_analog_raw = Some(st.analog_raw);
            self.last_st50_total_steps_mod65536 = Some(st.total_steps_mod65536);
        }
    }

    pub(crate) fn record_ack6_buffer(&mut self, free_slots: u8) {
        self.last_buffer_free_slots = (free_slots <= 8).then_some(free_slots);
        self.last_buffer_source = self
            .last_buffer_free_slots
            .map(|_| "controller_ack6".to_owned());
        self.last_buffer_observed_epoch_ms = self.last_buffer_free_slots.map(|_| now_epoch_ms());
    }
}

/// One step in a multi-segment finite manual move (e.g. `SafeZ` first, then `XY`, then `Z`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ManualMoveSegment {
    pub delta_steps: [i32; 3],
    pub cruise_speed_mm_s: f64,
}

/// Configuration for the `M12.2` two-pass XY homing cycle (`IN2` X prox, `IN3` Y prox).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HomeXyConfig {
    /// Confirmed X proximity sensor offset in steps (`-94` steps = `-1.30 mm` from `07-xy0.pcapng`).
    pub x_sensor_offset_steps: i32,
    /// Confirmed Y proximity sensor offset in steps (`-72` steps = `-1.00 mm` from `07-xy0.pcapng`).
    pub y_sensor_offset_steps: i32,
    /// First-pass approach speed (`mm/s`).
    pub fast_speed_mm_s: f64,
    /// Second-pass precision confirmation speed (`mm/s`).
    pub slow_speed_mm_s: f64,
    /// Retract distance between fast and slow pass (`mm`, `25.4 mm` in SB3 `C3`).
    pub backoff_mm: f64,
    /// Maximum allowed search travel on X (`mm`).
    pub max_x_travel_mm: f64,
    /// Maximum allowed search travel on Y (`mm`).
    pub max_y_travel_mm: f64,
}

impl Default for HomeXyConfig {
    fn default() -> Self {
        Self {
            x_sensor_offset_steps: -94,
            y_sensor_offset_steps: -72,
            fast_speed_mm_s: 35.0,
            slow_speed_mm_s: 8.0,
            backoff_mm: 25.4,
            max_x_travel_mm: 650.0,
            max_y_travel_mm: 1250.0,
        }
    }
}

/// Configuration for the `M12.2` double-touch Z-plate probing cycle (`IN1` active low).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ProbeZConfig {
    /// Physical Z-plate thickness (`3.2 mm` confirmed for workshop ShopBot PRS).
    pub plate_thickness_mm: f64,
    /// Clearance height above Z0 after probing completes (`25.4 mm`).
    pub retract_height_mm: f64,
    /// First-pass descent speed (`mm/s`, conservative `5.0 mm/s`).
    pub fast_speed_mm_s: f64,
    /// Second-pass precision descent speed (`mm/s`, `3.5 mm/s`).
    pub slow_speed_mm_s: f64,
    /// Retract between touch 1 and touch 2 (`mm`).
    pub inter_touch_retract_mm: f64,
    /// Maximum allowed downward search travel (`mm`).
    pub max_travel_mm: f64,
    /// Maximum allowed discrepancy between touch 1 and touch 2 (`0.20 mm` per `R-026`).
    pub max_repeatability_mm: f64,
}

impl Default for ProbeZConfig {
    fn default() -> Self {
        Self {
            plate_thickness_mm: 3.2,
            retract_height_mm: 25.4,
            fast_speed_mm_s: 5.0,
            slow_speed_mm_s: 3.5,
            inter_touch_retract_mm: 12.0,
            max_travel_mm: 120.0,
            max_repeatability_mm: 0.20,
        }
    }
}

/// Default TTL for a hold-to-move continuous jog client lease (`AUD-001` / `ADR-0001`).
///
/// The desktop UI renews this lease every ~`120 ms` while the operator actively holds
/// the jog button/key. If the UI crashes, freezes, or disconnects without sending `blur`,
/// the V2xx worker automatically emits a clean deceleration stop (`0x78`) within `< 450 ms`.
pub const CONTINUOUS_JOG_LEASE_TTL: Duration = Duration::from_millis(450);

/// Monotonic client-held lease governing a continuous jog (`AUD-001`).
///
/// Purely monotonic (`Instant`) and deterministic so unit tests can exercise hold,
/// renewal, client freeze/loss, and stale reconnection without real USB hardware.
#[derive(Debug, Default)]
pub struct JogLeaseState {
    next_lease_id: u64,
    active_lease_id: Option<u64>,
    expires_at: Option<Instant>,
}

impl JogLeaseState {
    /// Mints a new unique monotonic lease valid until `now + ttl`.
    pub fn start(&mut self, now: Instant, ttl: Duration) -> u64 {
        self.next_lease_id = self.next_lease_id.saturating_add(1).max(1);
        let id = self.next_lease_id;
        self.active_lease_id = Some(id);
        self.expires_at = Some(now + ttl);
        id
    }

    /// Renews an active, non-expired lease held by the matching owner.
    ///
    /// Returns `false` if the lease ID does not match or has already expired (preventing
    /// a reconnected or second client from implicitly extending a previous jog).
    pub fn renew(&mut self, lease_id: u64, now: Instant, ttl: Duration) -> bool {
        if self.active_lease_id != Some(lease_id) {
            return false;
        }
        let Some(exp) = self.expires_at else {
            return false;
        };
        if now >= exp {
            self.active_lease_id = None;
            self.expires_at = None;
            return false;
        }
        self.expires_at = Some(now + ttl);
        true
    }

    /// Returns `true` strictly when `lease_id` is active and `now < expires_at`.
    #[must_use]
    pub fn is_valid(&self, lease_id: u64, now: Instant) -> bool {
        self.active_lease_id == Some(lease_id) && self.expires_at.is_some_and(|exp| now < exp)
    }

    /// Returns the currently active lease ID if non-expired.
    #[must_use]
    pub fn active_lease_id(&self, now: Instant) -> Option<u64> {
        match (self.active_lease_id, self.expires_at) {
            (Some(id), Some(exp)) if now < exp => Some(id),
            _ => None,
        }
    }

    /// Revokes the active lease (or a specific `lease_id` if provided).
    pub fn revoke(&mut self, only_if_id: Option<u64>) {
        if only_if_id.is_none() || self.active_lease_id == only_if_id {
            self.active_lease_id = None;
            self.expires_at = None;
        }
    }
}

/// Synchronous admission and cancellation arbiter for the single V2xx worker (`AUD-005`).
///
/// Prevents:
/// - losing a `stop_motion()` received between command admission and worker pickup;
/// - queueing manual moves onto the worker channel while a `LEVEL 6` job is running or paused;
/// - double-starting two concurrent operations.
#[derive(Debug, Default)]
pub struct WorkerArbitration {
    next_op_id: u64,
    active_op_id: Option<u64>,
    active_is_job: bool,
    cancelled_op_id: Option<u64>,
}

impl WorkerArbitration {
    /// Atomically reserves the worker for a new operation before enqueuing on the channel.
    pub fn try_admit(&mut self, is_job: bool) -> Result<u64, ProtocolError> {
        if self.active_op_id.is_some() {
            let msg = if self.active_is_job {
                "un job LEVEL 6 est actif ou en pause — reprenez ou arrêtez-le avant toute autre commande"
            } else {
                "un mouvement ou une opération est déjà en cours — attendez la fin ou appuyez sur Stop"
            };
            return Err(ProtocolError::PreFlightSafetyBlocked(msg.to_owned()));
        }
        self.next_op_id = self.next_op_id.saturating_add(1).max(1);
        let id = self.next_op_id;
        self.active_op_id = Some(id);
        self.active_is_job = is_job;
        self.cancelled_op_id = None;
        Ok(id)
    }

    /// Records an immediate stop targeting the currently admitted operation (even if not yet picked up).
    pub fn cancel_active(&mut self) {
        if let Some(id) = self.active_op_id {
            self.cancelled_op_id = Some(id);
        }
    }

    /// Returns `true` if `op_id` was cancelled at any point after admission.
    #[must_use]
    pub fn is_cancelled(&self, op_id: u64) -> bool {
        self.cancelled_op_id == Some(op_id)
    }

    /// Returns `true` if a `LEVEL 6` job is currently admitted (even before worker pickup) or active.
    #[must_use]
    pub fn has_active_job(&self) -> bool {
        self.active_op_id.is_some() && self.active_is_job
    }

    /// Returns `true` if any operation is currently admitted/active.
    #[must_use]
    pub fn is_busy(&self) -> bool {
        self.active_op_id.is_some()
    }

    /// Releases the worker reservation when `op_id` terminates (normal completion, cancel, or error).
    pub fn finish(&mut self, op_id: u64) {
        if self.active_op_id == Some(op_id) {
            self.active_op_id = None;
            self.active_is_job = false;
            if self.cancelled_op_id == Some(op_id) {
                self.cancelled_op_id = None;
            }
        }
    }
}

struct OpFinishGuard<'a> {
    arb: &'a Arc<Mutex<WorkerArbitration>>,
    op_id: u64,
}

impl Drop for OpFinishGuard<'_> {
    fn drop(&mut self) {
        if let Ok(mut guard) = self.arb.lock() {
            guard.finish(self.op_id);
        }
    }
}

const OUTPUT_CMD_QUEUED: u8 = 0;
const OUTPUT_CMD_CANCELLED_BEFORE_TX: u8 = 1;
const OUTPUT_CMD_IN_FLIGHT: u8 = 2;

enum WorkerCommand {
    MoveSegments {
        op_id: u64,
        segments: Vec<ManualMoveSegment>,
    },
    StartContinuousJog {
        op_id: u64,
        lease_id: u64,
        axis: ConstrainedAxis,
        dir: i8,
        speed_mm_s: f64,
        max_steps: Option<u32>,
    },
    HomeXy {
        op_id: u64,
        config: HomeXyConfig,
    },
    ProbeZ {
        op_id: u64,
        config: ProbeZConfig,
    },
    SetHardwareZSteps {
        op_id: u64,
        z_steps: i32,
        reply: mpsc::SyncSender<Result<i32, ProtocolError>>,
    },
    SetOutputs {
        authority: HardwareAuthorityLevel,
        outputs_low: u8,
        outputs_high: u8,
        expected_stop_epoch: Option<u64>,
        deadline: Instant,
        tx_state: Arc<AtomicU8>,
        reply: mpsc::SyncSender<Result<u8, ProtocolError>>,
    },
    /// Atomically sets ONLY the requested output bit(s) on top of fresh live `ST50[49]` (`Action 3`).
    SetOutputBits {
        authority: HardwareAuthorityLevel,
        set_mask_low: u8,
        set_mask_high: u8,
        expected_stop_epoch: Option<u64>,
        deadline: Instant,
        tx_state: Arc<AtomicU8>,
        reply: mpsc::SyncSender<Result<u8, ProtocolError>>,
    },
    /// Clears only the masked output bits without ever enabling a new bit (`AUD-002`).
    ClearOutputBits {
        mask_low: u8,
        mask_high: u8,
        reply: mpsc::SyncSender<Result<u8, ProtocolError>>,
    },
    /// Priority disarm request emitted by general Stop when idle (`AUD-002`).
    DisarmAllOutputs,
    RunDryRunJob {
        op_id: u64,
        job: Box<LiveDryRunJob>,
        event_tx: Option<mpsc::Sender<LiveJobEvent>>,
    },
    Disconnect,
}

/// RAII reservation token returned by [`LiveV2xxManualSession::reserve_dry_run_job`].
///
/// Guarantees that if journal creation or pre-launch setup fails before
/// [`LiveV2xxManualSession::launch_reserved_dry_run_job`], the worker reservation is
/// automatically released without touching any previously running job.
pub struct ReservedJobToken<'a> {
    session: &'a LiveV2xxManualSession,
    op_id: u64,
    consumed: bool,
}

impl ReservedJobToken<'_> {
    #[must_use]
    pub const fn op_id(&self) -> u64 {
        self.op_id
    }
}

impl Drop for ReservedJobToken<'_> {
    fn drop(&mut self) {
        if !self.consumed {
            self.session.rollback_admitted_operation(self.op_id);
        }
    }
}

/// Lock-free, cloneable stop trigger extracted from [`LiveV2xxManualSession`] (`INT-AUDIT-02.4`).
///
/// Allows the IPC server to fire `0x78` / second-Stop / arbitration cancellation / lease revocation
/// IMMEDIATELY without waiting for the `MachineDaemon` mutex during a slow `.sbp` import.
#[derive(Clone)]
pub struct LiveStopHandle {
    stop_flag: Arc<AtomicBool>,
    abort_retract_stop_flag: Arc<AtomicBool>,
    disarm_outputs_flag: Arc<AtomicBool>,
    stop_epoch: Arc<AtomicU64>,
    arbitration: Arc<Mutex<WorkerArbitration>>,
    jog_lease: Arc<Mutex<JogLeaseState>>,
}

impl LiveStopHandle {
    /// Constructs a `LiveStopHandle` from explicit shared atomics (used in lock-free IPC tests).
    #[must_use]
    pub fn from_parts(
        stop_flag: Arc<AtomicBool>,
        abort_retract_stop_flag: Arc<AtomicBool>,
        arbitration: Arc<Mutex<WorkerArbitration>>,
        jog_lease: Arc<Mutex<JogLeaseState>>,
    ) -> Self {
        Self {
            stop_flag,
            abort_retract_stop_flag,
            disarm_outputs_flag: Arc::new(AtomicBool::new(false)),
            stop_epoch: Arc::new(AtomicU64::new(0)),
            arbitration,
            jog_lease,
        }
    }

    /// Whether a previously delivered Stop still covers the worker under the daemon lock.
    /// A desktop request already in progress may have admitted another operation in the meantime.
    #[must_use]
    pub fn covers_active_operation(&self) -> bool {
        self.arbitration
            .lock()
            .is_ok_and(|arb| arb.active_op_id.is_none_or(|id| arb.is_cancelled(id)))
    }

    /// Fires immediate deceleration stop (and second-Stop retract halt if already stopping),
    /// increments `stop_epoch` to invalidate any in-flight `COM7` / queued output activation,
    /// AND flags priority output disarm so a manual spindle at idle is cut immediately (`AUD-002`).
    pub fn trigger_stop(&self) {
        self.stop_epoch.fetch_add(1, Ordering::SeqCst);
        let already_stopping = self.stop_flag.swap(true, Ordering::SeqCst);
        if already_stopping {
            self.abort_retract_stop_flag.store(true, Ordering::SeqCst);
        }
        self.disarm_outputs_flag.store(true, Ordering::SeqCst);
        if let Ok(mut arb) = self.arbitration.lock() {
            arb.cancel_active();
        }
        if let Ok(mut lease) = self.jog_lease.lock() {
            lease.revoke(None);
        }
    }
}

/// Persistent handle to a live V2xx controller running at `LEVEL 5` (or `LEVEL 6` / `LEVEL 7`).
pub struct LiveV2xxManualSession {
    tx: Sender<WorkerCommand>,
    stop_flag: Arc<AtomicBool>,
    /// Dedicated second-Stop flag allowing an operator to interrupt an abort's `SafeZ` retract (`INT-AUDIT-02.2`).
    abort_retract_stop_flag: Arc<AtomicBool>,
    /// Priority output disarm trigger picked up by the worker even when idle (`AUD-002`).
    disarm_outputs_flag: Arc<AtomicBool>,
    /// Monotonic counter incremented on every Stop to invalidate concurrent `COM7` / output requests (`Action 1`).
    stop_epoch: Arc<AtomicU64>,
    /// Live runtime gate preventing any late queued output activation after L7 re-lock (`AUD-003`).
    spindle_outputs_allowed: Arc<AtomicBool>,
    pause_flag: Arc<AtomicBool>,
    resume_flag: Arc<AtomicBool>,
    pause_actions: Arc<Mutex<VecDeque<PauseAction>>>,
    feed_override_pct: Arc<AtomicU16>,
    arbitration: Arc<Mutex<WorkerArbitration>>,
    jog_lease: Arc<Mutex<JogLeaseState>>,
    telemetry: Arc<Mutex<LiveV2xxTelemetry>>,
    worker: Option<JoinHandle<()>>,
}

impl LiveV2xxManualSession {
    /// Connects to the unique `V2xxController` over `nusb` CP210x userspace USB (`LEVEL 5`).
    ///
    /// Fails closed BEFORE opening USB if `authority < Level5ManualMotion`.
    pub fn connect(authority: HardwareAuthorityLevel) -> Result<Self, ProtocolError> {
        ensure_authority(authority, HardwareAuthorityLevel::Level5ManualMotion)?;

        let sleep_guard = SleepInhibitor::acquire();
        let (info, discovered) = find_unique_device(ShopBotUsbRole::V2xxController)?;
        let link = Cp210xReadOnlyLink::open_v2xx(&info)?;
        Self::connect_internal(authority, link, LiveUsbSpindlePort, discovered, sleep_guard)
    }

    /// Connects a real worker loop against an injected [`V2xxByteLink`] and [`SpindleRpmPort`],
    /// enabling full end-to-end L5/L6/L7 worker integration tests without USB hardware.
    pub fn connect_with_link<L, S>(
        authority: HardwareAuthorityLevel,
        link: L,
        spindle_port: S,
        discovered: DiscoveredShopBotUsb,
    ) -> Result<Self, ProtocolError>
    where
        L: V2xxByteLink + 'static,
        S: SpindleRpmPort + 'static,
    {
        ensure_authority(authority, HardwareAuthorityLevel::Level5ManualMotion)?;
        Self::connect_internal(
            authority,
            link,
            spindle_port,
            discovered,
            SleepInhibitor::inactive(),
        )
    }

    #[allow(clippy::too_many_lines)]
    fn connect_internal<L, S>(
        authority: HardwareAuthorityLevel,
        mut link: L,
        spindle_port: S,
        discovered: DiscoveredShopBotUsb,
        sleep_guard: SleepInhibitor,
    ) -> Result<Self, ProtocolError>
    where
        L: V2xxByteLink + 'static,
        S: SpindleRpmPort + 'static,
    {
        ensure_authority(authority, HardwareAuthorityLevel::Level5ManualMotion)?;

        // Pre-flight identity & ST50 safety validation before exposing the live session.
        let id_cmd = V2xxControlCommand::ReadIdentity64.encode();
        link.bulk_write(&id_cmd)?;
        let id_bytes = link.bulk_read_exact(64, IO_TIMEOUT)?;
        let identity_ascii = sanitize_ascii(&id_bytes);

        let st_initial = exchange_st50(&mut link, &V2xxControlCommand::PollStatus)?;
        if st_initial.firmware_version != V2XX_FIRMWARE_222 {
            return Err(ProtocolError::PreFlightSafetyBlocked(format!(
                "firmware contrôleur inattendu {} (attendu {V2XX_FIRMWARE_222})",
                st_initial.firmware_version
            )));
        }
        if st_initial.outputs_low != 0 {
            return Err(ProtocolError::PreFlightSafetyBlocked(format!(
                "sorties numériques non nulles à la connexion : OUT=0x{:02X} (0x00 exigé en M12.1)",
                st_initial.outputs_low
            )));
        }

        let mut initial_telemetry = LiveV2xxTelemetry {
            connected: true,
            device: discovered,
            identity_ascii,
            firmware_version: st_initial.firmware_version,
            axis_steps: st_initial.axis_steps,
            last_st50_axis_steps: st_initial.axis_steps,
            position_mm: steps_to_mm(st_initial.axis_steps),
            position_provenance: PositionProvenance::ControllerSt50,
            inputs_low: st_initial.inputs_low,
            inputs_high: st_initial.inputs_high,
            outputs_low: st_initial.outputs_low,
            outputs_disarm_state: OutputsDisarmState::ConfirmedOff,
            in1_z_plate: st_initial.in1_z_plate_high(),
            in2_x_prox: st_initial.in2_x_prox_triggered(),
            in3_y_prox: st_initial.in3_y_prox_triggered(),
            in4_stop: st_initial.in4_stop_triggered(),
            moving: false,
            continuous_axis: None,
            active_operation: None,
            homing_xy_completed: false,
            homing_xy_repeatability_mm: None,
            z_probe_completed: false,
            z_probe_completed_op_id: None,
            z_probe_repeatability_mm: None,
            z_probe_plate_reminder: false,
            job_run_id: None,
            job_plan_sha256: None,
            job_phase: LiveJobPhase::Idle,
            pause_manual_jog_occurred: false,
            pause_reentry_verified: false,
            paused_pose_steps: None,
            job_projected_events: 0,
            job_confirmed_events: 0,
            job_total_events: 0,
            job_planned_duration_s: 0.0,
            job_elapsed_active_s: 0.0,
            job_paused_s: 0.0,
            feed_override_pct: 100,
            spindle_rpm_confirmed: None,
            spindle_rpm_observed_epoch_ms: None,
            last_st50_raw_hex: None,
            last_st50_observed_epoch_ms: None,
            last_st50_stream_summary: None,
            last_st50_analog_raw: None,
            last_st50_total_steps_mod65536: None,
            last_buffer_free_slots: None,
            last_buffer_source: None,
            last_buffer_observed_epoch_ms: None,
            blocks_buffered_total: 0,
            blocks_confirmed_total: 0,
            inhibited_outputs_count: 0,
            sleep_inhibitor_active: sleep_guard.is_active(),
            poll_count: 1,
            last_error: None,
        };
        initial_telemetry.apply_st50(&st_initial);

        let telemetry = Arc::new(Mutex::new(initial_telemetry));
        let stop_flag = Arc::new(AtomicBool::new(false));
        let abort_retract_stop_flag = Arc::new(AtomicBool::new(false));
        let disarm_outputs_flag = Arc::new(AtomicBool::new(false));
        let stop_epoch = Arc::new(AtomicU64::new(0));
        let spindle_outputs_allowed = Arc::new(AtomicBool::new(false));
        let pause_flag = Arc::new(AtomicBool::new(false));
        let resume_flag = Arc::new(AtomicBool::new(false));
        let pause_actions = Arc::new(Mutex::new(VecDeque::new()));
        let feed_override_pct = Arc::new(AtomicU16::new(100));
        let arbitration = Arc::new(Mutex::new(WorkerArbitration::default()));
        let jog_lease = Arc::new(Mutex::new(JogLeaseState::default()));
        let (tx, rx) = mpsc::channel::<WorkerCommand>();

        let worker_tel = Arc::clone(&telemetry);
        let worker_stop = Arc::clone(&stop_flag);
        let worker_abort_retract_stop = Arc::clone(&abort_retract_stop_flag);
        let worker_disarm_outputs = Arc::clone(&disarm_outputs_flag);
        let worker_stop_epoch = Arc::clone(&stop_epoch);
        let worker_spindle_allowed = Arc::clone(&spindle_outputs_allowed);
        let worker_pause = Arc::clone(&pause_flag);
        let worker_resume = Arc::clone(&resume_flag);
        let worker_pause_actions = Arc::clone(&pause_actions);
        let worker_override = Arc::clone(&feed_override_pct);
        let worker_arb = Arc::clone(&arbitration);
        let worker_lease = Arc::clone(&jog_lease);
        let worker = thread::Builder::new()
            .name("fabsbp-v2xx-l5".to_owned())
            .spawn(move || {
                run_worker_loop(
                    link,
                    spindle_port,
                    sleep_guard,
                    &rx,
                    &worker_stop,
                    &worker_abort_retract_stop,
                    &worker_disarm_outputs,
                    &worker_stop_epoch,
                    &worker_spindle_allowed,
                    &worker_pause,
                    &worker_resume,
                    &worker_pause_actions,
                    &worker_override,
                    &worker_arb,
                    &worker_lease,
                    &worker_tel,
                );
            })
            .map_err(|e| ProtocolError::Io(format!("impossible de lancer le thread V2xx : {e}")))?;

        Ok(Self {
            tx,
            stop_flag,
            abort_retract_stop_flag,
            disarm_outputs_flag,
            stop_epoch,
            spindle_outputs_allowed,
            pause_flag,
            resume_flag,
            pause_actions,
            feed_override_pct,
            arbitration,
            jog_lease,
            telemetry,
            worker: Some(worker),
        })
    }

    /// Returns the latest non-blocking hardware telemetry snapshot.
    #[must_use]
    pub fn telemetry(&self) -> LiveV2xxTelemetry {
        self.telemetry
            .lock()
            .map_or_else(|e| e.into_inner().clone(), |g| g.clone())
    }

    /// Returns the currently active continuous-jog lease ID, if any.
    #[must_use]
    pub fn active_jog_lease_id(&self) -> Option<u64> {
        self.jog_lease
            .lock()
            .ok()
            .and_then(|g| g.active_lease_id(Instant::now()))
    }

    /// Renews an active continuous-jog lease held by the owning client (`AUD-001`).
    #[must_use]
    pub fn renew_continuous_jog_lease(&self, lease_id: u64) -> bool {
        self.jog_lease
            .lock()
            .is_ok_and(|mut g| g.renew(lease_id, Instant::now(), CONTINUOUS_JOG_LEASE_TTL))
    }

    /// Returns the current monotonic `stop_epoch` counter (incremented on every Stop).
    #[must_use]
    pub fn stop_epoch(&self) -> u64 {
        self.stop_epoch.load(Ordering::SeqCst)
    }

    /// Returns a cloneable lock-free handle capable of firing immediate stop from outside the daemon mutex.
    #[must_use]
    pub fn stop_handle(&self) -> LiveStopHandle {
        LiveStopHandle {
            stop_flag: Arc::clone(&self.stop_flag),
            abort_retract_stop_flag: Arc::clone(&self.abort_retract_stop_flag),
            disarm_outputs_flag: Arc::clone(&self.disarm_outputs_flag),
            stop_epoch: Arc::clone(&self.stop_epoch),
            arbitration: Arc::clone(&self.arbitration),
            jog_lease: Arc::clone(&self.jog_lease),
        }
    }

    /// Immediately signals any active motion or continuous jog to decelerate cleanly (`0x78`),
    /// increments `stop_epoch` to cancel concurrent `COM7` / queued output activations,
    /// AND requests immediate digital output disarm (`0xF0 00 00`) even when idle (`AUD-002`).
    pub fn stop_motion(&self) {
        self.stop_epoch.fetch_add(1, Ordering::SeqCst);
        let already_stopping = self.stop_flag.swap(true, Ordering::SeqCst);
        if already_stopping {
            self.abort_retract_stop_flag.store(true, Ordering::SeqCst);
        }
        self.disarm_outputs_flag.store(true, Ordering::SeqCst);
        if let Ok(mut arb) = self.arbitration.lock() {
            arb.cancel_active();
        }
        if let Ok(mut lease) = self.jog_lease.lock() {
            lease.revoke(None);
        }
        let _ = self.tx.send(WorkerCommand::DisarmAllOutputs);
    }

    /// Stops held manual jogging on window blur WITHOUT disarming outputs or interrupting a job.
    pub fn stop_jog_only(&self) {
        self.stop_flag.store(true, Ordering::SeqCst);
        if let Ok(mut arb) = self.arbitration.lock() {
            arb.cancel_active();
        }
        if let Ok(mut lease) = self.jog_lease.lock() {
            lease.revoke(None);
        }
    }

    /// Atomically updates the runtime `LEVEL 7` output permission gate checked by the worker
    /// immediately before any non-zero `0xF0` write (`AUD-003`).
    pub fn set_spindle_outputs_allowed(&self, allowed: bool) {
        self.spindle_outputs_allowed
            .store(allowed, Ordering::SeqCst);
    }

    /// Marks the telemetry output disarm state explicitly (e.g. `Disarming` / `UnconfirmedUnknown`).
    pub fn set_outputs_disarm_state(&self, state: OutputsDisarmState) {
        if let Ok(mut guard) = self.telemetry.lock() {
            guard.outputs_disarm_state = state;
        }
    }

    /// Returns `true` when a `LEVEL 6` job is admitted (even before worker pickup), running, or paused.
    #[must_use]
    pub fn has_active_job_or_admitted(&self) -> bool {
        if self.arbitration.lock().is_ok_and(|a| a.has_active_job()) {
            return true;
        }
        matches!(
            self.telemetry().job_phase,
            LiveJobPhase::Running | LiveJobPhase::Paused
        )
    }

    /// Includes operations admitted before worker pickup and between probe segments.
    #[must_use]
    pub fn active_operation_id(&self) -> Option<u64> {
        self.arbitration
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .active_op_id
    }

    /// Returns `true` when ANY manual or automated operation is admitted or actively moving.
    #[must_use]
    pub fn has_active_operation(&self) -> bool {
        self.arbitration.lock().is_ok_and(|a| a.is_busy()) || self.telemetry().moving
    }

    /// Clears any prior motorized Z-probe completion flags so a previous probe can never
    /// resurrect `Trusted` Z state after a failed manual Z0 write or tool change (`INT-AUDIT-02.2`).
    pub fn invalidate_z_probe_state(&self) {
        if let Ok(mut guard) = self.telemetry.lock() {
            guard.z_probe_completed = false;
            guard.z_probe_completed_op_id = None;
            guard.z_probe_plate_reminder = false;
        }
    }

    fn admit_operation(&self, is_job: bool) -> Result<u64, ProtocolError> {
        let mut arb = self
            .arbitration
            .lock()
            .map_err(|_| ProtocolError::Io("verrou d'arbitrage worker corrompu".to_owned()))?;
        let op_id = arb.try_admit(is_job)?;
        self.stop_flag.store(false, Ordering::SeqCst);
        self.abort_retract_stop_flag.store(false, Ordering::SeqCst);
        if is_job {
            self.pause_flag.store(false, Ordering::SeqCst);
            self.resume_flag.store(false, Ordering::SeqCst);
        }
        Ok(op_id)
    }

    fn rollback_admitted_operation(&self, op_id: u64) {
        if let Ok(mut arb) = self.arbitration.lock() {
            arb.finish(op_id);
        }
    }

    /// Queues one or more finite ramped linear moves (e.g. incremental jog or `GoToCoordinates`).
    pub fn enqueue_move_segments(
        &self,
        segments: Vec<ManualMoveSegment>,
    ) -> Result<(), ProtocolError> {
        let snap = self.telemetry();
        if !snap.connected {
            return Err(ProtocolError::Disconnected);
        }
        if snap.in4_stop {
            return Err(ProtocolError::PreFlightSafetyBlocked(
                "bouton Stop (IN4) actif — mouvement refusé".to_owned(),
            ));
        }
        if snap.outputs_low != 0 {
            return Err(ProtocolError::PreFlightSafetyBlocked(format!(
                "sorties non nulles (OUT=0x{:02X}) — mouvement refusé en M12.1",
                snap.outputs_low
            )));
        }
        let op_id = self.admit_operation(false)?;
        if self
            .tx
            .send(WorkerCommand::MoveSegments { op_id, segments })
            .is_err()
        {
            self.rollback_admitted_operation(op_id);
            return Err(ProtocolError::Disconnected);
        }
        Ok(())
    }

    /// Starts continuous single-axis hold-to-move jogging bound to a monotonic client lease.
    ///
    /// Returns the minted `lease_id` that the caller must renew periodically via
    /// `renew_continuous_jog_lease` while the jog control remains actively held.
    pub fn start_continuous_jog(
        &self,
        axis: ConstrainedAxis,
        dir: i8,
        speed_mm_s: f64,
        max_steps: Option<u32>,
    ) -> Result<u64, ProtocolError> {
        if dir != 1 && dir != -1 {
            return Err(ProtocolError::ConstrainedMotionBoundViolation(
                "direction de jog invalide (attendu +1 ou -1)".to_owned(),
            ));
        }
        let snap = self.telemetry();
        if !snap.connected {
            return Err(ProtocolError::Disconnected);
        }
        if snap.in4_stop {
            return Err(ProtocolError::PreFlightSafetyBlocked(
                "bouton Stop (IN4) actif — jog refusé".to_owned(),
            ));
        }
        if snap.outputs_low != 0 {
            return Err(ProtocolError::PreFlightSafetyBlocked(format!(
                "sorties non nulles (OUT=0x{:02X}) — jog refusé en M12.1",
                snap.outputs_low
            )));
        }
        if let Some(limit) = max_steps {
            if limit == 0 {
                return Err(ProtocolError::PreFlightSafetyBlocked(
                    "butée logicielle déjà atteinte dans cette direction".to_owned(),
                ));
            }
        }
        let op_id = self.admit_operation(false)?;
        let lease_id = self
            .jog_lease
            .lock()
            .map_err(|_| ProtocolError::Io("verrou bail jog corrompu".to_owned()))?
            .start(Instant::now(), CONTINUOUS_JOG_LEASE_TTL);
        if self
            .tx
            .send(WorkerCommand::StartContinuousJog {
                op_id,
                lease_id,
                axis,
                dir,
                speed_mm_s,
                max_steps,
            })
            .is_err()
        {
            if let Ok(mut lease) = self.jog_lease.lock() {
                lease.revoke(Some(lease_id));
            }
            self.rollback_admitted_operation(op_id);
            return Err(ProtocolError::Disconnected);
        }
        Ok(lease_id)
    }

    /// Starts the `M12.2` two-pass XY homing cycle (`IN2` X prox, `IN3` Y prox).
    ///
    /// Fails closed before emitting any motion if `IN2`, `IN3`, `IN4` is already active
    /// or `OUT != 0x00`.
    pub fn start_home_xy(&self, config: HomeXyConfig) -> Result<(), ProtocolError> {
        let snap = self.telemetry();
        if !snap.connected {
            return Err(ProtocolError::Disconnected);
        }
        if snap.in4_stop {
            return Err(ProtocolError::PreFlightSafetyBlocked(
                "bouton Stop (IN4) actif — référencement XY refusé".to_owned(),
            ));
        }
        if snap.outputs_low != 0 {
            return Err(ProtocolError::PreFlightSafetyBlocked(format!(
                "sorties non nulles (OUT=0x{:02X}) — référencement XY refusé",
                snap.outputs_low
            )));
        }
        if snap.in2_x_prox {
            return Err(ProtocolError::PreFlightSafetyBlocked(
                "capteur fin de course X (IN2) déjà actif — dégagez l'axe X (+X) avant de référencer"
                    .to_owned(),
            ));
        }
        if snap.in3_y_prox {
            return Err(ProtocolError::PreFlightSafetyBlocked(
                "capteur fin de course Y (IN3) déjà actif — dégagez l'axe Y (+Y) avant de référencer"
                    .to_owned(),
            ));
        }
        let op_id = self.admit_operation(false)?;
        if self
            .tx
            .send(WorkerCommand::HomeXy { op_id, config })
            .is_err()
        {
            self.rollback_admitted_operation(op_id);
            return Err(ProtocolError::Disconnected);
        }
        Ok(())
    }

    /// Starts the `M12.2` double-touch Z-plate probing cycle (`IN1` active low, `128 B` blocks).
    ///
    /// Returns the admitted operation ID (`op_id`) so the caller can bind the declared Z surface
    /// strictly to this specific probe operation (`INT-AUDIT-02.2`).
    /// Fails closed before emitting any motion if `IN1` is already triggered (`0`),
    /// `IN4` is active, or `OUT != 0x00`.
    pub fn start_probe_z(&self, config: ProbeZConfig) -> Result<u64, ProtocolError> {
        let snap = self.telemetry();
        if !snap.connected {
            return Err(ProtocolError::Disconnected);
        }
        if snap.in4_stop {
            return Err(ProtocolError::PreFlightSafetyBlocked(
                "bouton Stop (IN4) actif — palpage Z refusé".to_owned(),
            ));
        }
        if snap.outputs_low != 0 {
            return Err(ProtocolError::PreFlightSafetyBlocked(format!(
                "sorties non nulles (OUT=0x{:02X}) — palpage Z refusé",
                snap.outputs_low
            )));
        }
        if !snap.in1_z_plate {
            return Err(ProtocolError::PreFlightSafetyBlocked(
                "platine Z (IN1) déjà en contact ou court-circuitée (IN1=0) — vérifiez la platine et la pince crocodile avant de palper"
                    .to_owned(),
            ));
        }
        let op_id = self.admit_operation(false)?;
        self.invalidate_z_probe_state();
        if self
            .tx
            .send(WorkerCommand::ProbeZ { op_id, config })
            .is_err()
        {
            self.rollback_admitted_operation(op_id);
            return Err(ProtocolError::Disconnected);
        }
        Ok(op_id)
    }

    /// Writes the V2xx hardware Z step counter (`0x81`) while preserving X and Y counters,
    /// and blocks until `ST50` readback confirms the exact written Z value (`AUD-008`).
    pub fn set_hardware_z_steps(&self, z_steps: i32) -> Result<(), ProtocolError> {
        let snap = self.telemetry();
        if !snap.connected {
            return Err(ProtocolError::Disconnected);
        }
        let op_id = self.admit_operation(false)?;
        self.invalidate_z_probe_state();
        let (reply_tx, reply_rx) = mpsc::sync_channel(1);
        if self
            .tx
            .send(WorkerCommand::SetHardwareZSteps {
                op_id,
                z_steps,
                reply: reply_tx,
            })
            .is_err()
        {
            self.rollback_admitted_operation(op_id);
            return Err(ProtocolError::Disconnected);
        }
        match reply_rx.recv_timeout(Duration::from_secs(3)) {
            Ok(Ok(confirmed_z)) if confirmed_z == z_steps => Ok(()),
            Ok(Ok(actual_z)) => Err(ProtocolError::PreFlightSafetyBlocked(format!(
                "relecture matériel Z0 incohérente : écrit {z_steps} pas, relu {actual_z} pas"
            ))),
            Ok(Err(err)) => Err(err),
            Err(RecvTimeoutError::Timeout) => Err(ProtocolError::Io(
                "délai dépassé en attente de confirmation matérielle 0x81 pour Z0".to_owned(),
            )),
            Err(RecvTimeoutError::Disconnected) => Err(ProtocolError::Disconnected),
        }
    }

    /// Atomically reserves the worker for a `LEVEL 6` dry-run job BEFORE creating its journal (`INT-AUDIT-02.1`).
    ///
    /// Fails closed if `authority < Level6`, disconnected, `IN4` active, `OUT != 0`, or another
    /// operation/job is already admitted or running — without disturbing any active job's state.
    pub fn reserve_dry_run_job(
        &self,
        authority: HardwareAuthorityLevel,
    ) -> Result<ReservedJobToken<'_>, ProtocolError> {
        ensure_authority(
            authority,
            HardwareAuthorityLevel::Level6AutomatedNonCuttingJob,
        )?;
        let snap = self.telemetry();
        if !snap.connected {
            return Err(ProtocolError::Disconnected);
        }
        if snap.in4_stop {
            return Err(ProtocolError::PreFlightSafetyBlocked(
                "bouton Stop (IN4) actif — démarrage refusé".to_owned(),
            ));
        }
        if snap.outputs_low != 0 {
            return Err(ProtocolError::PreFlightSafetyBlocked(format!(
                "sorties non nulles (OUT=0x{:02X}) — exécution à vide LEVEL 6 refusée",
                snap.outputs_low
            )));
        }
        let op_id = self.admit_operation(true)?;
        Ok(ReservedJobToken {
            session: self,
            op_id,
            consumed: false,
        })
    }

    /// Launches a previously reserved `LEVEL 6` dry-run job on the worker thread.
    pub fn launch_reserved_dry_run_job(
        &self,
        mut token: ReservedJobToken<'_>,
        mut job: LiveDryRunJob,
        event_tx: Option<mpsc::Sender<LiveJobEvent>>,
    ) -> Result<(), ProtocolError> {
        let op_id = token.op_id;
        job.run_id = op_id;
        if self
            .tx
            .send(WorkerCommand::RunDryRunJob {
                op_id,
                job: Box::new(job),
                event_tx,
            })
            .is_err()
        {
            // Drop of `token` will roll back `op_id`.
            return Err(ProtocolError::Disconnected);
        }
        token.consumed = true;
        Ok(())
    }

    /// Starts a `LEVEL 6 — DRY-RUN` automated `.sbp` execution (`OUT == 0x00` enforced).
    ///
    /// Fails closed if `authority < Level6AutomatedNonCuttingJob`.
    pub fn start_dry_run_job(
        &self,
        authority: HardwareAuthorityLevel,
        job: LiveDryRunJob,
    ) -> Result<(), ProtocolError> {
        let token = self.reserve_dry_run_job(authority)?;
        self.launch_reserved_dry_run_job(token, job, None)
    }

    /// Requests a clean pause (`0x78` + `SafeZ` retract) during a `LEVEL 6` dry-run job.
    pub fn pause_job(&self) {
        self.pause_flag.store(true, Ordering::SeqCst);
    }

    #[must_use]
    pub fn pause_pending(&self) -> bool {
        self.pause_flag.load(Ordering::SeqCst)
    }

    /// Accept Resume only while the worker reports a confirmed hold and re-entry is verified (`M14`).
    pub fn resume_job(&self) -> Result<(), ProtocolError> {
        let tel = self
            .telemetry
            .lock()
            .map_err(|_| ProtocolError::PreFlightSafetyBlocked("télémétrie indisponible".into()))?;
        tel.job_phase.request_resume_checked(
            tel.pause_manual_jog_occurred,
            tel.pause_reentry_verified,
            &self.resume_flag,
        )
    }

    /// Enqueues a bounded finite manual jog while a `LEVEL 6` dry-run job is in confirmed pause (`M14`).
    pub fn enqueue_pause_manual_jog(
        &self,
        delta_steps: [i32; 3],
        cruise_speed_mm_s: f64,
    ) -> Result<(), ProtocolError> {
        let tel = self
            .telemetry
            .lock()
            .map_err(|_| ProtocolError::PreFlightSafetyBlocked("télémétrie indisponible".into()))?;
        if tel.job_phase != LiveJobPhase::Paused {
            return Err(ProtocolError::PreFlightSafetyBlocked(
                "jog pendant pause réservé à une pause confirmée".into(),
            ));
        }
        if tel.moving {
            return Err(ProtocolError::PreFlightSafetyBlocked(
                "mouvement de pause déjà en cours — attendez l'arrêt".into(),
            ));
        }
        if tel.in4_stop {
            return Err(ProtocolError::PreFlightSafetyBlocked(
                "bouton Stop (IN4) actif — jog manuel refusé".into(),
            ));
        }
        drop(tel);
        let mut queue = self
            .pause_actions
            .lock()
            .map_err(|_| ProtocolError::PreFlightSafetyBlocked("file pause corrompue".into()))?;
        if !queue.is_empty() {
            return Err(ProtocolError::PreFlightSafetyBlocked(
                "une action de pause est déjà en attente".into(),
            ));
        }
        queue.push_back(PauseAction::ManualJog {
            delta_steps,
            cruise_speed_mm_s,
        });
        Ok(())
    }

    /// Enqueues controlled re-entry preparation (`SafeZ -> paused XY`, `ST50` verified) during pause (`M14`).
    pub fn enqueue_pause_prepare_reentry(&self) -> Result<(), ProtocolError> {
        let tel = self
            .telemetry
            .lock()
            .map_err(|_| ProtocolError::PreFlightSafetyBlocked("télémétrie indisponible".into()))?;
        if tel.job_phase != LiveJobPhase::Paused {
            return Err(ProtocolError::PreFlightSafetyBlocked(
                "préparation de ré-entrée réservée à une pause confirmée".into(),
            ));
        }
        if !tel.pause_manual_jog_occurred {
            return Err(ProtocolError::PreFlightSafetyBlocked(
                "aucun jog manuel en pause — reprise directe déjà autorisée".into(),
            ));
        }
        if tel.moving {
            return Err(ProtocolError::PreFlightSafetyBlocked(
                "mouvement de pause déjà en cours — attendez l'arrêt".into(),
            ));
        }
        if tel.in4_stop {
            return Err(ProtocolError::PreFlightSafetyBlocked(
                "bouton Stop (IN4) actif — préparation ré-entrée refusée".into(),
            ));
        }
        drop(tel);
        let mut queue = self
            .pause_actions
            .lock()
            .map_err(|_| ProtocolError::PreFlightSafetyBlocked("file pause corrompue".into()))?;
        if !queue.is_empty() {
            return Err(ProtocolError::PreFlightSafetyBlocked(
                "une action de pause est déjà en attente".into(),
            ));
        }
        queue.push_back(PauseAction::PrepareReentry);
        Ok(())
    }

    /// Sets digital outputs (`0xF0`) on the live V2xx controller (`M15` / `LEVEL 7`).
    ///
    /// - Clearing outputs (`0x00, 0x00`) is ALWAYS permitted at any authority level for safety.
    /// - Activating any new output bit requires `HardwareAuthorityLevel::Level7SpindleOutputControl`
    ///   AND `spindle_outputs_allowed == true` (`AUD-003`), and is cancelled automatically if the
    ///   caller times out or a Stop fires before worker execution (`Actions 1-2`).
    pub fn set_outputs(
        &self,
        authority: HardwareAuthorityLevel,
        outputs_low: u8,
        outputs_high: u8,
    ) -> Result<u8, ProtocolError> {
        self.set_outputs_with_timeout(
            authority,
            outputs_low,
            outputs_high,
            None,
            Duration::from_secs(3),
        )
    }

    /// Like [`Self::set_outputs`] with explicit `expected_stop_epoch` and timeout (`Actions 1-2`).
    pub fn set_outputs_with_timeout(
        &self,
        authority: HardwareAuthorityLevel,
        outputs_low: u8,
        outputs_high: u8,
        expected_stop_epoch: Option<u64>,
        timeout: Duration,
    ) -> Result<u8, ProtocolError> {
        let cur_low = self.telemetry().outputs_low;
        let enables_new_bits = (outputs_low & !cur_low) != 0 || outputs_high != 0;
        if enables_new_bits {
            ensure_authority(
                authority,
                HardwareAuthorityLevel::Level7SpindleOutputControl,
            )?;
            if !self.spindle_outputs_allowed.load(Ordering::SeqCst) {
                return Err(ProtocolError::PreFlightSafetyBlocked(
                    "LEVEL 7 verrouillé — activation de sortie refusée".to_owned(),
                ));
            }
            if expected_stop_epoch.is_some_and(|e| self.stop_epoch.load(Ordering::SeqCst) != e) {
                return Err(ProtocolError::PreFlightSafetyBlocked(
                    "activation de sortie annulée : Stop reçu entre-temps".to_owned(),
                ));
            }
        }
        let tx_state = Arc::new(AtomicU8::new(OUTPUT_CMD_QUEUED));
        let deadline = Instant::now() + timeout;
        let (reply_tx, reply_rx) = mpsc::sync_channel(1);
        self.tx
            .send(WorkerCommand::SetOutputs {
                authority,
                outputs_low,
                outputs_high,
                expected_stop_epoch,
                deadline,
                tx_state: Arc::clone(&tx_state),
                reply: reply_tx,
            })
            .map_err(|_| ProtocolError::Disconnected)?;
        match reply_rx.recv_timeout(timeout) {
            Ok(res) => res,
            Err(RecvTimeoutError::Timeout) => {
                // Distinguish queued-and-cancelled from already-transmitted in-flight (`Point 2`).
                if tx_state
                    .compare_exchange(
                        OUTPUT_CMD_QUEUED,
                        OUTPUT_CMD_CANCELLED_BEFORE_TX,
                        Ordering::SeqCst,
                        Ordering::SeqCst,
                    )
                    .is_ok()
                {
                    Err(ProtocolError::Io(
                        "délai dépassé avant transmission sorties ST50[49] (demande annulée)"
                            .to_owned(),
                    ))
                } else {
                    Err(ProtocolError::Io(
                        "commande de sortie déjà transmise au contrôleur : confirmation en attente (état des sorties inconnu jusqu’à relecture ST50)"
                            .to_owned(),
                    ))
                }
            }
            Err(RecvTimeoutError::Disconnected) => {
                let _ = tx_state.compare_exchange(
                    OUTPUT_CMD_QUEUED,
                    OUTPUT_CMD_CANCELLED_BEFORE_TX,
                    Ordering::SeqCst,
                    Ordering::SeqCst,
                );
                Err(ProtocolError::Disconnected)
            }
        }
    }

    /// Atomically sets ONLY the requested output bit(s) on top of the controller's fresh live
    /// `ST50[49]` state, NEVER copying stale bits from other peripherals (`Actions 1-3`).
    pub fn set_output_bits(
        &self,
        authority: HardwareAuthorityLevel,
        set_mask_low: u8,
        set_mask_high: u8,
        expected_stop_epoch: Option<u64>,
    ) -> Result<u8, ProtocolError> {
        self.set_output_bits_with_timeout(
            authority,
            set_mask_low,
            set_mask_high,
            expected_stop_epoch,
            Duration::from_secs(3),
        )
    }

    /// Like [`Self::set_output_bits`] with an explicit timeout (`Actions 1-3`).
    pub fn set_output_bits_with_timeout(
        &self,
        authority: HardwareAuthorityLevel,
        set_mask_low: u8,
        set_mask_high: u8,
        expected_stop_epoch: Option<u64>,
        timeout: Duration,
    ) -> Result<u8, ProtocolError> {
        ensure_authority(
            authority,
            HardwareAuthorityLevel::Level7SpindleOutputControl,
        )?;
        if !self.spindle_outputs_allowed.load(Ordering::SeqCst) {
            return Err(ProtocolError::PreFlightSafetyBlocked(
                "LEVEL 7 verrouillé — activation de sortie refusée".to_owned(),
            ));
        }
        if expected_stop_epoch.is_some_and(|e| self.stop_epoch.load(Ordering::SeqCst) != e) {
            return Err(ProtocolError::PreFlightSafetyBlocked(
                "activation de sortie annulée : Stop reçu pendant la préparation".to_owned(),
            ));
        }
        let tx_state = Arc::new(AtomicU8::new(OUTPUT_CMD_QUEUED));
        let deadline = Instant::now() + timeout;
        let (reply_tx, reply_rx) = mpsc::sync_channel(1);
        self.tx
            .send(WorkerCommand::SetOutputBits {
                authority,
                set_mask_low,
                set_mask_high,
                expected_stop_epoch,
                deadline,
                tx_state: Arc::clone(&tx_state),
                reply: reply_tx,
            })
            .map_err(|_| ProtocolError::Disconnected)?;
        match reply_rx.recv_timeout(timeout) {
            Ok(res) => res,
            Err(RecvTimeoutError::Timeout) => {
                // Distinguish queued-and-cancelled from already-transmitted in-flight (`Point 2`).
                if tx_state
                    .compare_exchange(
                        OUTPUT_CMD_QUEUED,
                        OUTPUT_CMD_CANCELLED_BEFORE_TX,
                        Ordering::SeqCst,
                        Ordering::SeqCst,
                    )
                    .is_ok()
                {
                    Err(ProtocolError::Io(
                        "délai dépassé avant transmission d'activation de sortie ST50[49] (demande annulée)"
                            .to_owned(),
                    ))
                } else {
                    Err(ProtocolError::Io(
                        "commande de sortie déjà transmise au contrôleur : confirmation en attente (état des sorties inconnu jusqu’à relecture ST50)"
                            .to_owned(),
                    ))
                }
            }
            Err(RecvTimeoutError::Disconnected) => {
                let _ = tx_state.compare_exchange(
                    OUTPUT_CMD_QUEUED,
                    OUTPUT_CMD_CANCELLED_BEFORE_TX,
                    Ordering::SeqCst,
                    Ordering::SeqCst,
                );
                Err(ProtocolError::Disconnected)
            }
        }
    }

    /// Atomically clears ONLY the specified output bits without ever turning any bit ON (`AUD-002`).
    ///
    /// Always permitted at any authority level, even when another output (e.g. dust extraction)
    /// remains active.
    pub fn clear_output_bits(&self, mask_low: u8, mask_high: u8) -> Result<u8, ProtocolError> {
        let (reply_tx, reply_rx) = mpsc::sync_channel(1);
        self.tx
            .send(WorkerCommand::ClearOutputBits {
                mask_low,
                mask_high,
                reply: reply_tx,
            })
            .map_err(|_| ProtocolError::Disconnected)?;
        match reply_rx.recv_timeout(Duration::from_secs(3)) {
            Ok(res) => res,
            Err(RecvTimeoutError::Timeout) => Err(ProtocolError::Io(
                "délai dépassé (3 s) en attente de coupure partielle sorties ST50[49]".to_owned(),
            )),
            Err(RecvTimeoutError::Disconnected) => Err(ProtocolError::Disconnected),
        }
    }

    /// Immediately clears all digital outputs (`0xF0 00 00`) on the live V2xx controller and
    /// verifies `ST50[49] == 0x00` (`AUD-003`).
    pub fn clear_all_outputs(&self) -> Result<(), ProtocolError> {
        self.set_outputs_disarm_state(OutputsDisarmState::Disarming);
        match self.set_outputs(HardwareAuthorityLevel::Level5ManualMotion, 0, 0) {
            Ok(0) => {
                self.set_outputs_disarm_state(OutputsDisarmState::ConfirmedOff);
                Ok(())
            }
            Ok(actual) => {
                self.set_outputs_disarm_state(OutputsDisarmState::UnconfirmedUnknown);
                Err(ProtocolError::PreFlightSafetyBlocked(format!(
                    "coupure sorties non confirmée : ST50[49] = 0x{actual:02X}"
                )))
            }
            Err(err) => {
                self.set_outputs_disarm_state(OutputsDisarmState::UnconfirmedUnknown);
                Err(err)
            }
        }
    }

    /// Records the last Modbus-confirmed spindle RPM (`COM7` reg `0x0023`) in live telemetry.
    pub fn set_confirmed_spindle_rpm(&self, rpm: Option<u16>) {
        if let Ok(mut guard) = self.telemetry.lock() {
            guard.spindle_rpm_confirmed = rpm;
            if rpm.is_some() {
                guard.spindle_rpm_observed_epoch_ms = Some(now_epoch_ms());
            }
        }
    }

    /// Updates live feed override percentage (`25..=150 %`, cutting segments only, lock-free).
    pub fn set_feed_override_pct(&self, pct: u16) {
        let clamped = pct.clamp(25, 150);
        self.feed_override_pct.store(clamped, Ordering::Relaxed);
        if let Ok(mut guard) = self.telemetry.lock() {
            guard.feed_override_pct = clamped;
        }
    }

    /// Cleanly stops any active move, shuts down the USB worker (`IFC_ENABLE = 0`), and joins.
    pub fn disconnect(mut self) {
        self.shutdown_internal();
    }

    /// Shuts down the USB worker, joins it, and returns the final telemetry (preserving
    /// `OutputsDisarmState::UnconfirmedUnknown` if output disarm could not be confirmed).
    pub fn disconnect_and_report(mut self) -> LiveV2xxTelemetry {
        self.shutdown_internal();
        self.telemetry()
    }

    /// Shuts down the USB worker in place and returns the final telemetry (`Point 4`).
    pub fn shutdown(&mut self) -> LiveV2xxTelemetry {
        self.shutdown_internal();
        self.telemetry()
    }

    fn shutdown_internal(&mut self) {
        self.stop_flag.store(true, Ordering::SeqCst);
        let _ = self.tx.send(WorkerCommand::Disconnect);
        if let Some(handle) = self.worker.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for LiveV2xxManualSession {
    fn drop(&mut self) {
        self.shutdown_internal();
    }
}

/// Emits exact step bytes + smooth per-step ramp timer updates for a single 3D segment.
///
/// For pure 2D XY planar moves (`abs_z == 0 && abs_x > 0 && abs_y > 0`), uses the confirmed
/// V2xx firmware `222` 2-byte sub-tick phase interpolation opcodes (`0x03 <sub_byte>` when
/// `abs_x >= abs_y`, `0x05 <sub_byte>` when `abs_y > abs_x`, `sub_byte ∈ 0x04..=0xFE`,
/// `0x06` when simultaneous) matching real ShopBot3 captures (`04-sbp-air-nominal.pcapng`)
/// so minor-axis pulses have `< 1/256` tick jitter and stepper motors run whisper-smooth.
#[allow(
    clippy::too_many_arguments,
    clippy::too_many_lines,
    clippy::similar_names,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss
)]
pub(crate) fn push_interpolated_segment_steps(
    raw_stream: &mut Vec<u8>,
    delta: [i32; 3],
    v_entry: f64,
    v_cruise: f64,
    v_exit: f64,
    accel_mm_s2: f64,
    has_header: &mut bool,
    last_dir: &mut u8,
    last_reload: &mut u16,
) {
    let abs_x = delta[0].unsigned_abs();
    let abs_y = delta[1].unsigned_abs();
    let abs_z = delta[2].unsigned_abs();
    let major = abs_x.max(abs_y).max(abs_z);
    if major == 0 {
        return;
    }

    let dx_mm = f64::from(abs_x) / STEPS_PER_MM_XY;
    let dy_mm = f64::from(abs_y) / STEPS_PER_MM_XY;
    let dz_mm = f64::from(abs_z) / STEPS_PER_MM_Z;
    let len_mm = dx_mm.hypot(dy_mm).hypot(dz_mm).max(1e-6);
    let steps_per_mm_eff = f64::from(major) / len_mm;

    let dir_byte =
        u8::from(delta[0] >= 0) | (u8::from(delta[1] >= 0) << 1) | (u8::from(delta[2] >= 0) << 2);

    let v0 = v_entry.max(3.5);
    let v1 = v_exit.max(3.5);
    let vc = v_cruise.max(v0).max(v1);
    let r0 = compute_timer_reload(v0 * steps_per_mm_eff);

    if !*has_header || dir_byte != *last_dir {
        push_header_40(raw_stream, dir_byte, r0);
        *has_header = true;
        *last_dir = dir_byte;
        *last_reload = r0;
    } else if r0 != *last_reload {
        push_timer_update(raw_stream, dir_byte, r0);
        *last_reload = r0;
    }

    let emit_ramp_timer = |raw: &mut Vec<u8>, step: u32, last_r: &mut u16| {
        if step == 0 {
            return;
        }
        let s_done = (f64::from(step) / f64::from(major)) * len_mm;
        let s_rem = (len_mm - s_done).max(0.0);
        let v_up = v0.mul_add(v0, 2.0 * accel_mm_s2 * s_done).sqrt();
        let v_dn = v1.mul_add(v1, 2.0 * accel_mm_s2 * s_rem).sqrt();
        let v_now = vc.min(v_up).min(v_dn).max(3.5);
        let reload = compute_timer_reload(v_now * steps_per_mm_eff);
        if reload != *last_r {
            push_timer_update(raw, dir_byte, reload);
            *last_r = reload;
        }
    };

    // Pure 2D XY diagonal: use V2xx sub-tick phase interpolation (`0x03`/`0x05`).
    if abs_z == 0 && abs_x > 0 && abs_y > 0 {
        if abs_x == abs_y {
            for step in 0..major {
                emit_ramp_timer(raw_stream, step, last_reload);
                raw_stream.push(0x06);
            }
            return;
        }
        let (major_byte, sub_opcode, m_big, m_small) = if abs_x > abs_y {
            (0x02_u8, 0x03_u8, u64::from(abs_x), u64::from(abs_y))
        } else {
            (0x04_u8, 0x05_u8, u64::from(abs_y), u64::from(abs_x))
        };

        let mut acc = 0_u64;
        let mut pending_simul = false;
        for step in 0..major {
            emit_ramp_timer(raw_stream, step, last_reload);
            if pending_simul {
                raw_stream.push(0x06);
                pending_simul = false;
                acc += m_small;
                continue;
            }
            let acc_next = acc + m_small;
            if acc_next < m_big {
                raw_stream.push(major_byte);
                acc = acc_next;
            } else {
                // Exact fractional crossing time inside this major tick: t_cross in (0, 1].
                let t_cross = ((m_big - acc) as f64) / (m_small as f64);
                acc = acc_next - m_big;
                let delay_256 = (t_cross * 256.0).round() as i32;
                let sub = 256 - delay_256;
                if sub >= 255 {
                    raw_stream.push(0x06);
                } else if sub <= 3 {
                    // Too close to end of tick: defer minor step to `0x06` on next tick if safe.
                    if step + 1 < major && (acc + m_small) < m_big {
                        raw_stream.push(major_byte);
                        pending_simul = true;
                    } else {
                        raw_stream.push(sub_opcode);
                        raw_stream.push(0x04);
                    }
                } else {
                    raw_stream.push(sub_opcode);
                    raw_stream.push(sub as u8);
                }
            }
        }
        return;
    }

    // Single-axis or 3D XY+Z move: deterministic integer 3D Bresenham with smooth per-step ramp.
    let mut err_x = 0_u64;
    let mut err_y = 0_u64;
    let mut err_z = 0_u64;
    let major64 = u64::from(major);
    let ax = u64::from(abs_x);
    let ay = u64::from(abs_y);
    let az = u64::from(abs_z);

    for step in 0..major {
        emit_ramp_timer(raw_stream, step, last_reload);
        let mut mask = 0_u8;
        err_x += ax;
        if err_x >= major64 {
            err_x -= major64;
            mask |= 0x02;
        }
        err_y += ay;
        if err_y >= major64 {
            err_y -= major64;
            mask |= 0x04;
        }
        err_z += az;
        if err_z >= major64 {
            err_z -= major64;
            mask |= 0x08;
        }
        if mask != 0 {
            raw_stream.push(mask);
        }
    }
}

pub(crate) fn linear_ramp(
    delta_steps: [i32; 3],
    cruise_speed_mm_s: f64,
) -> crate::live_dry_run::MotionRamp {
    let z_only = delta_steps[0] == 0 && delta_steps[1] == 0;
    let max_speed = if z_only {
        MANUAL_MAX_SPEED_Z_MM_S
    } else {
        MANUAL_MAX_SPEED_XY_MM_S
    };
    let v_cruise = cruise_speed_mm_s.clamp(3.5, max_speed);
    let v_start = MANUAL_START_SPEED_MM_S.min(v_cruise);

    crate::live_dry_run::MotionRamp {
        delta: delta_steps,
        entry: v_start,
        cruise: v_cruise,
        exit: v_start,
        accel: MANUAL_ACCEL_MM_S2,
    }
}

/// Encodes a single bounded linear move with smooth trapezoidal acceleration & deceleration
/// ramps into `192 B` V2xx motion blocks (`±0` steps verified before returning).
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub fn encode_ramped_linear_steps(
    delta_steps: [i32; 3],
    cruise_speed_mm_s: f64,
) -> Result<Vec<Vec<u8>>, ProtocolError> {
    let abs_x = delta_steps[0].unsigned_abs();
    let abs_y = delta_steps[1].unsigned_abs();
    let abs_z = delta_steps[2].unsigned_abs();
    let major = abs_x.max(abs_y).max(abs_z);
    if major == 0 {
        return Ok(Vec::new());
    }

    let ramp = linear_ramp(delta_steps, cruise_speed_mm_s);
    let mut raw_stream = Vec::with_capacity((major as usize) * 2 + 128);
    raw_stream.extend_from_slice(&[0x74, 0x00]);
    let mut has_header = false;
    let mut last_dir = 0_u8;
    let mut last_reload = 0_u16;
    push_interpolated_segment_steps(
        &mut raw_stream,
        delta_steps,
        ramp.entry,
        ramp.cruise,
        ramp.exit,
        ramp.accel,
        &mut has_header,
        &mut last_dir,
        &mut last_reload,
    );
    raw_stream.push(0x78);
    let blocks = pack_stream_192(&raw_stream)?;

    // Independently verify every checksum and exact ±0 step decode BEFORE returning.
    let mut concat = Vec::with_capacity(blocks.len() * (V2XX_CUT_BLOCK_LEN - 1));
    for block in &blocks {
        concat.extend_from_slice(verify_motion_block(block)?);
    }
    let decoded = decode_step_stream(&concat)?;
    if !decoded.ended_cleanly || decoded.delta_steps != delta_steps {
        return Err(ProtocolError::ConstrainedMotionBoundViolation(format!(
            "vérification pré-USB échouée : attendu {delta_steps:?}, décodé {:?}",
            decoded.delta_steps
        )));
    }
    Ok(blocks)
}

pub(crate) fn push_header_40(out: &mut Vec<u8>, dir_byte: u8, reload: u16) {
    let header_reload = reload.min(0xEFFF);
    let [h_hi, h_lo] = header_reload.to_be_bytes();
    out.extend_from_slice(&[0x40, dir_byte, 0, 0, 0, 0, h_hi, h_lo]);
    if reload >= 0xF000 {
        let [r_hi, r_lo] = reload.to_be_bytes();
        out.push(0x60 | (r_hi & 0x0F));
        out.push(r_lo);
    }
}

pub(crate) fn push_timer_update(out: &mut Vec<u8>, dir_byte: u8, reload: u16) {
    if reload >= 0xF000 {
        let [r_hi, r_lo] = reload.to_be_bytes();
        out.push(0x60 | (r_hi & 0x0F));
        out.push(r_lo);
    } else {
        let [h_hi, h_lo] = reload.to_be_bytes();
        out.extend_from_slice(&[0x40, dir_byte, 0, 0, 0, 0, h_hi, h_lo]);
    }
}

pub(crate) fn pack_stream_192(stream: &[u8]) -> Result<Vec<Vec<u8>>, ProtocolError> {
    // V2xx executes concatenated 191-byte payloads as ONE continuous byte stream.
    // Never insert `0x00` padding inside non-final blocks (any `0x00` before `0x78`
    // acts as an idle timer tick and causes audible stutter).
    let payload_cap = V2XX_CUT_BLOCK_LEN - 1;
    let mut blocks = Vec::new();
    for chunk in stream.chunks(payload_cap) {
        blocks.push(frame_motion_block(chunk, V2XX_CUT_BLOCK_LEN)?);
    }
    Ok(blocks)
}

fn build_clean_stop_block(
    dir_byte: u8,
    step_bit: u8,
    start_speed_mm_s: f64,
    spm: f64,
) -> Result<Vec<u8>, ProtocolError> {
    let mut payload = Vec::with_capacity(V2XX_CUT_BLOCK_LEN - 1);
    let tiers = 5_usize;
    let steps_per_tier = 12_usize;
    for tier in 0..tiers {
        #[allow(clippy::cast_precision_loss)]
        let frac = ((tier + 1) as f64) / (tiers as f64);
        let speed = start_speed_mm_s + (5.0 - start_speed_mm_s) * frac;
        let reload = compute_timer_reload(speed.max(5.0) * spm);
        push_timer_update(&mut payload, dir_byte, reload);
        payload.resize(payload.len() + steps_per_tier, step_bit);
    }
    payload.push(0x78);
    frame_motion_block(&payload, V2XX_CUT_BLOCK_LEN)
}

pub(crate) fn build_immediate_end_block() -> Result<Vec<u8>, ProtocolError> {
    frame_motion_block(&[0x78], V2XX_CUT_BLOCK_LEN)
}

pub(crate) fn exchange_st50<L: V2xxByteLink>(
    link: &mut L,
    cmd: &V2xxControlCommand,
) -> Result<V2xxStatus50, ProtocolError> {
    let encoded = cmd.encode();
    link.bulk_write(&encoded)?;
    let raw = link.bulk_read_exact(50, IO_TIMEOUT)?;
    V2xxStatus50::decode(&raw)
}

fn disarm_outputs_on_link<L: V2xxByteLink>(
    link: &mut L,
    telemetry: &Arc<Mutex<LiveV2xxTelemetry>>,
) -> Result<V2xxStatus50, ProtocolError> {
    if let Ok(mut guard) = telemetry.lock() {
        guard.outputs_disarm_state = OutputsDisarmState::Disarming;
    }
    match exchange_st50(link, &V2xxControlCommand::SetOutputs { low: 0, high: 0 }) {
        Ok(st) => {
            if let Ok(mut guard) = telemetry.lock() {
                guard.apply_st50(&st);
                if st.outputs_low != 0 {
                    guard.outputs_disarm_state = OutputsDisarmState::UnconfirmedUnknown;
                }
            }
            if st.outputs_low == 0 {
                Ok(st)
            } else {
                Err(ProtocolError::PreFlightSafetyBlocked(format!(
                    "coupure sorties non confirmée : ST50[49] = 0x{:02X}",
                    st.outputs_low
                )))
            }
        }
        Err(err) => {
            if let Ok(mut guard) = telemetry.lock() {
                guard.outputs_disarm_state = OutputsDisarmState::UnconfirmedUnknown;
            }
            Err(err)
        }
    }
}

#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
fn run_worker_loop<L: V2xxByteLink, S: SpindleRpmPort>(
    mut link: L,
    mut spindle_port: S,
    sleep_guard: SleepInhibitor,
    rx: &mpsc::Receiver<WorkerCommand>,
    stop_flag: &Arc<AtomicBool>,
    abort_retract_stop_flag: &Arc<AtomicBool>,
    disarm_outputs_flag: &Arc<AtomicBool>,
    stop_epoch: &Arc<AtomicU64>,
    spindle_outputs_allowed: &Arc<AtomicBool>,
    pause_flag: &Arc<AtomicBool>,
    resume_flag: &Arc<AtomicBool>,
    pause_actions: &Arc<Mutex<VecDeque<PauseAction>>>,
    feed_override_pct: &Arc<AtomicU16>,
    arbitration: &Arc<Mutex<WorkerArbitration>>,
    jog_lease: &Arc<Mutex<JogLeaseState>>,
    telemetry: &Arc<Mutex<LiveV2xxTelemetry>>,
) {
    let is_cancelled = |op_id: u64| {
        stop_flag.load(Ordering::SeqCst)
            || arbitration.lock().is_ok_and(|arb| arb.is_cancelled(op_id))
    };

    loop {
        // Priority idle disarm triggered by general Stop (`LiveStopHandle::trigger_stop`, `AUD-002`).
        if disarm_outputs_flag.swap(false, Ordering::SeqCst) {
            if let Err(err) = disarm_outputs_on_link(&mut link, telemetry) {
                record_error(
                    telemetry,
                    format!("Stop : coupure sorties non confirmée ({err})"),
                );
            }
        }

        let poll_timeout = if telemetry.lock().is_ok_and(|g| !g.outputs_confirmed_off()) {
            Duration::from_millis(25)
        } else {
            IDLE_POLL_INTERVAL
        };
        match rx.recv_timeout(poll_timeout) {
            Ok(WorkerCommand::Disconnect) | Err(RecvTimeoutError::Disconnected) => {
                if let Err(err) = disarm_outputs_on_link(&mut link, telemetry) {
                    record_error(
                        telemetry,
                        format!(
                            "Déconnexion : COUPURE SORTIES NON CONFIRMÉE ({err}) — vérifiez physiquement la broche et le bouton E-Stop"
                        ),
                    );
                }
                break;
            }
            Ok(WorkerCommand::MoveSegments { op_id, segments }) => {
                let _guard = OpFinishGuard {
                    arb: arbitration,
                    op_id,
                };
                if is_cancelled(op_id) {
                    continue;
                }
                if let Err(err) = execute_move_segments(&mut link, &segments, stop_flag, telemetry)
                {
                    record_error(telemetry, err.to_string());
                }
            }
            Ok(WorkerCommand::StartContinuousJog {
                op_id,
                lease_id,
                axis,
                dir,
                speed_mm_s,
                max_steps,
            }) => {
                let _guard = OpFinishGuard {
                    arb: arbitration,
                    op_id,
                };
                if is_cancelled(op_id)
                    || !jog_lease
                        .lock()
                        .is_ok_and(|g| g.is_valid(lease_id, Instant::now()))
                {
                    if let Ok(mut lease) = jog_lease.lock() {
                        lease.revoke(Some(lease_id));
                    }
                    continue;
                }
                if let Err(err) = execute_continuous_jog(
                    &mut link, axis, dir, speed_mm_s, max_steps, lease_id, jog_lease, stop_flag,
                    telemetry,
                ) {
                    record_error(telemetry, err.to_string());
                }
                if let Ok(mut lease) = jog_lease.lock() {
                    lease.revoke(Some(lease_id));
                }
            }
            Ok(WorkerCommand::HomeXy { op_id, config }) => {
                let _guard = OpFinishGuard {
                    arb: arbitration,
                    op_id,
                };
                if is_cancelled(op_id) {
                    continue;
                }
                if let Err(err) = execute_home_xy(&mut link, config, stop_flag, telemetry) {
                    record_error(telemetry, err.to_string());
                }
            }
            Ok(WorkerCommand::ProbeZ { op_id, config }) => {
                let _guard = OpFinishGuard {
                    arb: arbitration,
                    op_id,
                };
                if is_cancelled(op_id) {
                    continue;
                }
                if let Err(err) = execute_probe_z(&mut link, op_id, config, stop_flag, telemetry) {
                    record_error(telemetry, err.to_string());
                }
            }
            Ok(WorkerCommand::SetHardwareZSteps {
                op_id,
                z_steps,
                reply,
            }) => {
                let _guard = OpFinishGuard {
                    arb: arbitration,
                    op_id,
                };
                if is_cancelled(op_id) {
                    let _ = reply.send(Err(ProtocolError::PreFlightSafetyBlocked(
                        "pose Z0 annulée avant exécution".to_owned(),
                    )));
                    continue;
                }
                let cur = telemetry.lock().map_or([0, 0, 0], |g| g.axis_steps);
                match write_hardware_axis_steps(&mut link, [cur[0], cur[1], z_steps], telemetry) {
                    Ok(st_verify) => {
                        if let Ok(mut guard) = telemetry.lock() {
                            guard.z_probe_plate_reminder = false;
                        }
                        let _ = reply.send(Ok(st_verify.axis_steps[2]));
                    }
                    Err(err) => {
                        record_error(telemetry, err.to_string());
                        let _ = reply.send(Err(err));
                    }
                }
            }
            Ok(WorkerCommand::SetOutputs {
                authority,
                outputs_low,
                outputs_high,
                expected_stop_epoch,
                deadline,
                tx_state,
                reply,
            }) => {
                let cur_low = telemetry.lock().map_or(0, |g| g.outputs_low);
                let enables_new_bits = (outputs_low & !cur_low) != 0 || outputs_high != 0;
                if enables_new_bits {
                    // Drop expired/cancelled activations silently before touching USB (`Action 2`).
                    if tx_state.load(Ordering::SeqCst) != OUTPUT_CMD_QUEUED
                        || Instant::now() >= deadline
                    {
                        let _ = reply.send(Err(ProtocolError::PreFlightSafetyBlocked(
                            "activation de sortie expirée avant transmission".to_owned(),
                        )));
                        continue;
                    }
                    if expected_stop_epoch.is_some_and(|e| stop_epoch.load(Ordering::SeqCst) != e) {
                        let _ = reply.send(Err(ProtocolError::PreFlightSafetyBlocked(
                            "activation de sortie annulée : Stop reçu entre-temps".to_owned(),
                        )));
                        continue;
                    }
                    if ensure_authority(
                        authority,
                        HardwareAuthorityLevel::Level7SpindleOutputControl,
                    )
                    .is_err()
                    {
                        let _ = reply.send(Err(ProtocolError::AuthorityDenied {
                            active: authority,
                            required: HardwareAuthorityLevel::Level7SpindleOutputControl,
                        }));
                        continue;
                    }
                    if !spindle_outputs_allowed.load(Ordering::SeqCst) {
                        let _ = reply.send(Err(ProtocolError::PreFlightSafetyBlocked(
                            "LEVEL 7 reverrouillé — activation tardive de sortie refusée"
                                .to_owned(),
                        )));
                        continue;
                    }
                    // Atomically claim IN_FLIGHT right at the USB write boundary (`Point 2`).
                    if tx_state
                        .compare_exchange(
                            OUTPUT_CMD_QUEUED,
                            OUTPUT_CMD_IN_FLIGHT,
                            Ordering::SeqCst,
                            Ordering::SeqCst,
                        )
                        .is_err()
                    {
                        let _ = reply.send(Err(ProtocolError::PreFlightSafetyBlocked(
                            "activation de sortie annulée avant transmission".to_owned(),
                        )));
                        continue;
                    }
                }
                // Before transmitting any non-zero `0xF0`, mark output state uncertain until a fresh
                // `ST50` confirms the actual hardware state (`Point 1`).
                if let Ok(mut guard) = telemetry.lock() {
                    if outputs_low != 0 || outputs_high != 0 {
                        guard.outputs_disarm_state = OutputsDisarmState::UnconfirmedUnknown;
                    } else {
                        guard.outputs_disarm_state = OutputsDisarmState::Disarming;
                    }
                }
                match exchange_st50(
                    &mut link,
                    &V2xxControlCommand::SetOutputs {
                        low: outputs_low,
                        high: outputs_high,
                    },
                ) {
                    Ok(st) => {
                        if let Ok(mut guard) = telemetry.lock() {
                            guard.apply_st50(&st);
                            if outputs_low == 0 && st.outputs_low != 0 {
                                guard.outputs_disarm_state = OutputsDisarmState::UnconfirmedUnknown;
                            }
                        }
                        if st.outputs_low == outputs_low {
                            let _ = reply.send(Ok(st.outputs_low));
                        } else {
                            let err = ProtocolError::PreFlightSafetyBlocked(format!(
                                "miroir sorties ST50[49] incohérent : commandé 0x{outputs_low:02X}, relu 0x{:02X}",
                                st.outputs_low
                            ));
                            record_error(telemetry, err.to_string());
                            let _ = reply.send(Err(err));
                        }
                    }
                    Err(err) => {
                        if let Ok(mut guard) = telemetry.lock() {
                            guard.outputs_disarm_state = OutputsDisarmState::UnconfirmedUnknown;
                        }
                        let msg = if outputs_low != 0 || outputs_high != 0 {
                            // Activation may have taken effect on the controller; attempt disarm immediately (`Point 1`).
                            match disarm_outputs_on_link(&mut link, telemetry) {
                                Ok(_) => format!(
                                    "réponse d'activation sorties perdue ({err}) ; coupure défensive OUT=0x00 confirmée"
                                ),
                                Err(disarm_err) => format!(
                                    "réponse d'activation sorties perdue ({err}) ; COUPURE SORTIES NON CONFIRMÉE ({disarm_err})"
                                ),
                            }
                        } else {
                            err.to_string()
                        };
                        record_error(telemetry, msg.clone());
                        let _ = reply.send(Err(ProtocolError::Io(msg)));
                    }
                }
            }
            Ok(WorkerCommand::SetOutputBits {
                authority,
                set_mask_low,
                set_mask_high,
                expected_stop_epoch,
                deadline,
                tx_state,
                reply,
            }) => {
                // Reject expired, cancelled, post-Stop, or unauthorized activations BEFORE touching USB (`Actions 1-3`).
                if tx_state.load(Ordering::SeqCst) != OUTPUT_CMD_QUEUED
                    || Instant::now() >= deadline
                {
                    let _ = reply.send(Err(ProtocolError::PreFlightSafetyBlocked(
                        "activation de sortie expirée avant transmission".to_owned(),
                    )));
                    continue;
                }
                if expected_stop_epoch.is_some_and(|e| stop_epoch.load(Ordering::SeqCst) != e) {
                    let _ = reply.send(Err(ProtocolError::PreFlightSafetyBlocked(
                        "activation de sortie annulée : Stop reçu pendant la préparation"
                            .to_owned(),
                    )));
                    continue;
                }
                if ensure_authority(
                    authority,
                    HardwareAuthorityLevel::Level7SpindleOutputControl,
                )
                .is_err()
                {
                    let _ = reply.send(Err(ProtocolError::AuthorityDenied {
                        active: authority,
                        required: HardwareAuthorityLevel::Level7SpindleOutputControl,
                    }));
                    continue;
                }
                if !spindle_outputs_allowed.load(Ordering::SeqCst) {
                    let _ = reply.send(Err(ProtocolError::PreFlightSafetyBlocked(
                        "LEVEL 7 reverrouillé — activation tardive de sortie refusée".to_owned(),
                    )));
                    continue;
                }
                // Poll FRESH live ST50 so we ONLY set our own bit(s) and NEVER copy stale bits from another output (`Action 3`).
                let st_now = match exchange_st50(&mut link, &V2xxControlCommand::PollStatus) {
                    Ok(st) => {
                        if let Ok(mut guard) = telemetry.lock() {
                            guard.apply_st50(&st);
                        }
                        st
                    }
                    Err(err) => {
                        record_error(telemetry, err.to_string());
                        let _ = reply.send(Err(err));
                        continue;
                    }
                };
                if st_now.in4_stop_triggered() {
                    let _ = reply.send(Err(ProtocolError::PreFlightSafetyBlocked(
                        "bouton Stop (IN4) actif — activation de sortie refusée".to_owned(),
                    )));
                    continue;
                }
                // Re-check Stop/deadline/L7 and atomically claim IN_FLIGHT right at the write boundary (`Action 1`, `Point 2`).
                if Instant::now() >= deadline
                    || expected_stop_epoch.is_some_and(|e| stop_epoch.load(Ordering::SeqCst) != e)
                    || !spindle_outputs_allowed.load(Ordering::SeqCst)
                    || tx_state
                        .compare_exchange(
                            OUTPUT_CMD_QUEUED,
                            OUTPUT_CMD_IN_FLIGHT,
                            Ordering::SeqCst,
                            Ordering::SeqCst,
                        )
                        .is_err()
                {
                    let _ = reply.send(Err(ProtocolError::PreFlightSafetyBlocked(
                        "activation de sortie annulée juste avant transmission".to_owned(),
                    )));
                    continue;
                }
                let target_low = st_now.outputs_low | set_mask_low;
                // Mark output state uncertain BEFORE writing `0xF0` so a lost reply NEVER leaves `ConfirmedOff` (`Point 1`).
                if let Ok(mut guard) = telemetry.lock() {
                    if target_low != 0 || set_mask_high != 0 {
                        guard.outputs_disarm_state = OutputsDisarmState::UnconfirmedUnknown;
                    }
                }
                match exchange_st50(
                    &mut link,
                    &V2xxControlCommand::SetOutputs {
                        low: target_low,
                        high: set_mask_high,
                    },
                ) {
                    Ok(st) => {
                        if let Ok(mut guard) = telemetry.lock() {
                            guard.apply_st50(&st);
                        }
                        if st.outputs_low == target_low {
                            let _ = reply.send(Ok(st.outputs_low));
                        } else {
                            let err = ProtocolError::PreFlightSafetyBlocked(format!(
                                "miroir sorties ST50[49] incohérent : commandé 0x{target_low:02X}, relu 0x{:02X}",
                                st.outputs_low
                            ));
                            record_error(telemetry, err.to_string());
                            let _ = reply.send(Err(err));
                        }
                    }
                    Err(err) => {
                        if let Ok(mut guard) = telemetry.lock() {
                            guard.outputs_disarm_state = OutputsDisarmState::UnconfirmedUnknown;
                        }
                        let msg = if target_low != 0 || set_mask_high != 0 {
                            // Activation may have been applied by V2xx; attempt disarm immediately (`Point 1`).
                            match disarm_outputs_on_link(&mut link, telemetry) {
                                Ok(_) => format!(
                                    "réponse d'activation sortie perdue ({err}) ; coupure défensive OUT=0x00 confirmée"
                                ),
                                Err(disarm_err) => format!(
                                    "réponse d'activation sortie perdue ({err}) ; COUPURE SORTIES NON CONFIRMÉE ({disarm_err})"
                                ),
                            }
                        } else {
                            err.to_string()
                        };
                        record_error(telemetry, msg.clone());
                        let _ = reply.send(Err(ProtocolError::Io(msg)));
                    }
                }
            }
            Ok(WorkerCommand::ClearOutputBits {
                mask_low,
                mask_high,
                reply,
            }) => {
                // Read fresh controller output state before clearing strictly the masked bits (`AUD-002`).
                let current_low = match exchange_st50(&mut link, &V2xxControlCommand::PollStatus) {
                    Ok(st) => {
                        if let Ok(mut guard) = telemetry.lock() {
                            guard.apply_st50(&st);
                        }
                        st.outputs_low
                    }
                    Err(err) => {
                        if let Ok(mut guard) = telemetry.lock() {
                            guard.outputs_disarm_state = OutputsDisarmState::UnconfirmedUnknown;
                        }
                        record_error(telemetry, err.to_string());
                        let _ = reply.send(Err(err));
                        continue;
                    }
                };
                let target_low = current_low & !mask_low;
                let _ = mask_high;
                match exchange_st50(
                    &mut link,
                    &V2xxControlCommand::SetOutputs {
                        low: target_low,
                        high: 0,
                    },
                ) {
                    Ok(st) => {
                        if let Ok(mut guard) = telemetry.lock() {
                            guard.apply_st50(&st);
                            if (st.outputs_low & mask_low) != 0 {
                                guard.outputs_disarm_state = OutputsDisarmState::UnconfirmedUnknown;
                            }
                        }
                        if st.outputs_low == target_low {
                            let _ = reply.send(Ok(st.outputs_low));
                        } else {
                            let err = ProtocolError::PreFlightSafetyBlocked(format!(
                                "coupure partielle sorties ST50[49] incohérente : attendu 0x{target_low:02X}, relu 0x{:02X}",
                                st.outputs_low
                            ));
                            record_error(telemetry, err.to_string());
                            let _ = reply.send(Err(err));
                        }
                    }
                    Err(err) => {
                        if let Ok(mut guard) = telemetry.lock() {
                            guard.outputs_disarm_state = OutputsDisarmState::UnconfirmedUnknown;
                        }
                        record_error(telemetry, err.to_string());
                        let _ = reply.send(Err(err));
                    }
                }
            }
            Ok(WorkerCommand::DisarmAllOutputs) => {
                disarm_outputs_flag.store(false, Ordering::SeqCst);
                if let Err(err) = disarm_outputs_on_link(&mut link, telemetry) {
                    record_error(
                        telemetry,
                        format!("Stop : coupure sorties non confirmée ({err})"),
                    );
                }
            }
            Ok(WorkerCommand::RunDryRunJob {
                op_id,
                job,
                event_tx,
            }) => {
                let _guard = OpFinishGuard {
                    arb: arbitration,
                    op_id,
                };
                if is_cancelled(op_id) {
                    let _ = disarm_outputs_on_link(&mut link, telemetry);
                    if let Ok(mut guard) = telemetry.lock() {
                        guard.job_run_id = Some(op_id);
                        guard.job_phase = LiveJobPhase::Aborted;
                        guard.moving = false;
                        guard.active_operation = None;
                    }
                    if let Some(ref tx) = event_tx {
                        let _ = tx.send(LiveJobEvent::Aborted {
                            run_id: op_id,
                            detail: Some("annulé avant prise en charge worker".to_owned()),
                        });
                    }
                    continue;
                }
                let controls = DryRunControls {
                    stop_flag,
                    abort_retract_stop_flag,
                    spindle_outputs_allowed,
                    pause_flag,
                    resume_flag,
                    feed_override_pct,
                    pause_actions,
                    event_tx: event_tx.as_ref(),
                };
                if let Err(err) =
                    execute_dry_run_job(&mut link, &mut spindle_port, &job, &controls, telemetry)
                {
                    let usb_lost =
                        matches!(err, ProtocolError::Io(_) | ProtocolError::Disconnected);
                    // Guaranteed safe disarm attempt on EVERY fault exit (`AUD-001`).
                    let disarm_note = match disarm_outputs_on_link(&mut link, telemetry) {
                        Ok(_) => None,
                        Err(disarm_err) => Some(format!(
                            "COUPURE SORTIES NON CONFIRMÉE ({disarm_err}) — vérifiez physiquement la broche et le bouton E-Stop"
                        )),
                    };
                    let full_detail = match disarm_note {
                        Some(note) => format!("{err} ; {note}"),
                        None => err.to_string(),
                    };
                    if let Ok(mut guard) = telemetry.lock() {
                        guard.job_run_id = Some(op_id);
                        guard.job_phase = LiveJobPhase::Faulted;
                        guard.moving = false;
                        guard.pause_manual_jog_occurred = false;
                        guard.pause_reentry_verified = false;
                        guard.paused_pose_steps = None;
                        guard.active_operation = None;
                        if usb_lost {
                            guard.connected = false;
                        }
                    }
                    if let Some(ref tx) = event_tx {
                        let ev = if usb_lost {
                            LiveJobEvent::ControllerLost {
                                run_id: op_id,
                                detail: full_detail.clone(),
                            }
                        } else {
                            LiveJobEvent::Faulted {
                                run_id: op_id,
                                detail: full_detail.clone(),
                            }
                        };
                        let _ = tx.send(ev);
                    }
                    record_error(telemetry, full_detail);
                    if usb_lost {
                        break;
                    }
                }
            }
            Err(RecvTimeoutError::Timeout) => {
                match exchange_st50(&mut link, &V2xxControlCommand::PollStatus) {
                    Ok(st) => {
                        let should_disarm = (st.in4_stop_triggered() && st.outputs_low != 0)
                            || disarm_outputs_flag.swap(false, Ordering::SeqCst);
                        if let Ok(mut guard) = telemetry.lock() {
                            guard.apply_st50(&st);
                            guard.moving = false;
                            guard.continuous_axis = None;
                            guard.poll_count = guard.poll_count.saturating_add(1);
                        }
                        if should_disarm {
                            if let Err(err) = disarm_outputs_on_link(&mut link, telemetry) {
                                record_error(
                                    telemetry,
                                    format!("coupure sorties sur arrêt non confirmée ({err})"),
                                );
                            }
                        }
                    }
                    Err(err) => {
                        let may_have_outputs =
                            !telemetry.lock().is_ok_and(|g| g.outputs_confirmed_off());
                        let msg = if may_have_outputs {
                            // Always attempt `0xF0 00 00` disarm on idle read error whenever outputs were active or uncertain (`Action 5`, `Point 1`).
                            match disarm_outputs_on_link(&mut link, telemetry) {
                                Ok(_) => format!(
                                    "perte sondage 0xE0 : {err} ; coupure sorties OUT=0x00 confirmée"
                                ),
                                Err(disarm_err) => format!(
                                    "perte sondage 0xE0 : {err} ; COUPURE SORTIES NON CONFIRMÉE ({disarm_err})"
                                ),
                            }
                        } else {
                            // The worker is exiting without a final ST50. Keep the last mirror
                            // value for diagnostics, but do not confirm disarm from that old zero.
                            if let Ok(mut guard) = telemetry.lock() {
                                guard.outputs_disarm_state = OutputsDisarmState::UnconfirmedUnknown;
                            }
                            format!("perte sondage 0xE0 : {err} ; COUPURE SORTIES NON CONFIRMÉE")
                        };
                        record_error(telemetry, msg);
                        if let Ok(mut guard) = telemetry.lock() {
                            guard.connected = false;
                        }
                        break;
                    }
                }
            }
        }
    }

    if let Ok(mut guard) = telemetry.lock() {
        guard.connected = false;
        guard.moving = false;
        guard.continuous_axis = None;
    }
    drop(link);
    drop(sleep_guard);
}

fn record_error(telemetry: &Arc<Mutex<LiveV2xxTelemetry>>, msg: String) {
    if let Ok(mut guard) = telemetry.lock() {
        guard.moving = false;
        guard.continuous_axis = None;
        guard.active_operation = None;
        guard.last_error = Some(msg);
    }
}

pub(crate) fn prepare_stream_192<L: V2xxByteLink>(
    link: &mut L,
    allowed_outputs_mask: u8,
    required_outputs_mask: u8,
) -> Result<V2xxStatus50, ProtocolError> {
    let st_f9 = exchange_st50(
        link,
        &V2xxControlCommand::SetStreamBlockSize { payload_len: 191 },
    )?;
    if (st_f9.outputs_low & !allowed_outputs_mask) != 0 {
        return Err(ProtocolError::PreFlightSafetyBlocked(format!(
            "sorties non autorisées après 0xF9 : OUT=0x{:02X} (masque autorisé 0x{allowed_outputs_mask:02X})",
            st_f9.outputs_low
        )));
    }
    if (st_f9.outputs_low & required_outputs_mask) != required_outputs_mask {
        return Err(ProtocolError::PreFlightSafetyBlocked(format!(
            "perte des sorties broche requises avant mouvement : attendu 0x{required_outputs_mask:02X}, ST50[49]=0x{:02X}",
            st_f9.outputs_low
        )));
    }
    if st_f9.in4_stop_triggered() {
        return Err(ProtocolError::PreFlightSafetyBlocked(
            "bouton Stop (IN4) actif — flux refusé".to_owned(),
        ));
    }
    // Exact SB3 pre-stream CP210x PURGE RX FIFO (`bReq=0x12, wVal=0x0008`).
    link.vendor_out(0x12, 0x0008, &[])?;
    Ok(st_f9)
}

pub(crate) fn await_completion_and_idle<L: V2xxByteLink>(
    link: &mut L,
    telemetry: &Arc<Mutex<LiveV2xxTelemetry>>,
) -> Result<V2xxStatus50, ProtocolError> {
    let raw = link.bulk_read_exact(50, COMPLETION_ST50_TIMEOUT)?;
    let st_complete = V2xxStatus50::decode(&raw)?;
    thread::sleep(Duration::from_millis(40));
    let st_idle = exchange_st50(link, &V2xxControlCommand::PollStatus)?;
    if let Ok(mut guard) = telemetry.lock() {
        guard.apply_st50(&st_idle);
        guard.poll_count = guard.poll_count.saturating_add(1);
    }
    Ok(st_complete)
}

pub(crate) fn execute_move_segments<L: V2xxByteLink>(
    link: &mut L,
    segments: &[ManualMoveSegment],
    stop_flag: &Arc<AtomicBool>,
    telemetry: &Arc<Mutex<LiveV2xxTelemetry>>,
) -> Result<(), ProtocolError> {
    execute_move_segments_with_outputs(link, segments, 0, 0, stop_flag, telemetry)
}

pub(crate) fn execute_move_segments_with_outputs<L: V2xxByteLink>(
    link: &mut L,
    segments: &[ManualMoveSegment],
    allowed_outputs_mask: u8,
    required_outputs_mask: u8,
    stop_flag: &Arc<AtomicBool>,
    telemetry: &Arc<Mutex<LiveV2xxTelemetry>>,
) -> Result<(), ProtocolError> {
    if let Ok(mut guard) = telemetry.lock() {
        guard.moving = true;
        guard.continuous_axis = None;
        guard.last_error = None;
    }

    for seg in segments {
        if stop_flag.load(Ordering::SeqCst) {
            break;
        }
        if seg.delta_steps == [0, 0, 0] {
            continue;
        }
        let blocks = encode_ramped_linear_steps(seg.delta_steps, seg.cruise_speed_mm_s)?;
        if blocks.is_empty() {
            continue;
        }

        let _ = prepare_stream_192(link, allowed_outputs_mask, required_outputs_mask)?;
        let total = blocks.len();
        let mut aborted_mid_stream = false;

        for (idx, block) in blocks.iter().enumerate() {
            if idx > 0 && stop_flag.load(Ordering::SeqCst) {
                // Inject immediate clean `0x78` stream terminator so V2xx stops smoothly.
                let end_blk = build_immediate_end_block()?;
                link.bulk_write(&end_blk)?;
                let ack_raw = link.bulk_read_exact(6, IO_TIMEOUT)?;
                let _ = V2xxMotionAck6::decode(&ack_raw)?;
                aborted_mid_stream = true;
                break;
            }

            link.bulk_write(block)?;
            let ack_raw = link.bulk_read_exact(6, IO_TIMEOUT)?;
            let ack = V2xxMotionAck6::decode(&ack_raw)?;
            let in4 = (ack.inputs_low & input_bits::IN4_STOP) != 0;
            if let Ok(mut guard) = telemetry.lock() {
                guard.inputs_low = ack.inputs_low;
                guard.inputs_high = ack.inputs_high;
                guard.in4_stop = in4;
                guard.record_ack6_buffer(ack.free_slots);
                guard.blocks_buffered_total = guard.blocks_buffered_total.saturating_add(1);
            }
            if in4 {
                stop_flag.store(true, Ordering::SeqCst);
                if idx + 1 < total {
                    let end_blk = build_immediate_end_block()?;
                    let _ = link.bulk_write(&end_blk);
                    let _ = link.bulk_read_exact(6, IO_TIMEOUT);
                }
                aborted_mid_stream = true;
                break;
            }

            // Pace ring buffer: keep 3-4 blocks queued (`free_slots >= 4`) so the FIFO never
            // starves at high speeds while keeping Stop latency crisp.
            if idx + 1 < total && ack.free_slots <= 4 {
                let wait_ms = if ack.free_slots <= 2 { 35 } else { 15 };
                let mut waited = 0_u64;
                while waited < wait_ms && !stop_flag.load(Ordering::SeqCst) {
                    thread::sleep(Duration::from_millis(5));
                    waited += 5;
                }
            }
        }

        let _ = await_completion_and_idle(link, telemetry)?;
        if aborted_mid_stream {
            break;
        }
    }

    if let Ok(mut guard) = telemetry.lock() {
        guard.moving = false;
        guard.continuous_axis = None;
    }
    Ok(())
}

#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::too_many_arguments,
    clippy::too_many_lines
)]
fn execute_continuous_jog<L: V2xxByteLink>(
    link: &mut L,
    axis: ConstrainedAxis,
    dir: i8,
    speed_mm_s: f64,
    max_steps: Option<u32>,
    lease_id: u64,
    jog_lease: &Arc<Mutex<JogLeaseState>>,
    stop_flag: &Arc<AtomicBool>,
    telemetry: &Arc<Mutex<LiveV2xxTelemetry>>,
) -> Result<(), ProtocolError> {
    let lease_expired = || {
        !jog_lease
            .lock()
            .is_ok_and(|g| g.is_valid(lease_id, Instant::now()))
    };
    let max_spd = match axis {
        ConstrainedAxis::X | ConstrainedAxis::Y => MANUAL_MAX_SPEED_XY_MM_S,
        ConstrainedAxis::Z => MANUAL_MAX_SPEED_Z_MM_S,
    };
    let target_speed = speed_mm_s.clamp(V2XX_MIN_ENCODABLE_SPEED_MM_S, max_spd);
    let spm = axis.steps_per_mm();
    let dir_byte = if dir > 0 {
        axis.dir_bit_positive()
    } else {
        0x00
    };
    let step_bit = axis.step_bit();
    let payload_cap = V2XX_CUT_BLOCK_LEN - 1;
    // Reserve ~64 steps for the smooth deceleration ramp so we never cross a soft limit.
    let decel_reserve = 64_u32;

    if let Ok(mut guard) = telemetry.lock() {
        guard.moving = true;
        guard.continuous_axis = Some((axis, dir));
        guard.last_error = None;
    }

    let _ = prepare_stream_192(link, 0, 0)?;

    let mut steps_emitted = 0_u32;
    let mut block_index = 0_u32;
    let mut current_speed = MANUAL_START_SPEED_MM_S.min(target_speed);
    let mut last_reload = 0_u16;
    let mut stopped_by_lease_expiry = false;

    loop {
        let expired_now = lease_expired();
        let stop_now = stop_flag.load(Ordering::SeqCst) || expired_now;
        let remaining_budget = max_steps.map(|lim| lim.saturating_sub(steps_emitted));
        let hit_limit = remaining_budget.is_some_and(|rem| rem <= decel_reserve);

        if (stop_now || hit_limit) && block_index > 0 {
            if expired_now && !stop_flag.load(Ordering::SeqCst) {
                stopped_by_lease_expiry = true;
            }
            let stop_block = if hit_limit && remaining_budget.unwrap_or(0) < 60 {
                build_immediate_end_block()?
            } else {
                build_clean_stop_block(dir_byte, step_bit, current_speed, spm)?
            };
            link.bulk_write(&stop_block)?;
            let ack_raw = link.bulk_read_exact(6, CONTINUOUS_JOG_IO_TIMEOUT)?;
            let _ = V2xxMotionAck6::decode(&ack_raw)?;
            break;
        }
        if stop_now && block_index == 0 {
            if expired_now {
                stopped_by_lease_expiry = true;
            }
            break;
        }

        // Fill ALL 191 payload bytes completely (zero `0x00` NOP gaps before `0x78`!).
        let mut payload = Vec::with_capacity(payload_cap);
        if block_index == 0 {
            payload.extend_from_slice(&[0x74, 0x00]);
            let r0 = compute_timer_reload(current_speed * spm);
            push_header_40(&mut payload, dir_byte, r0);
            last_reload = r0;
        }

        let budget_cap =
            remaining_budget.map_or(payload_cap, |r| r.saturating_sub(decel_reserve) as usize);
        let mut block_steps = 0_usize;

        while payload.len() < payload_cap && block_steps < budget_cap {
            if current_speed < target_speed && block_steps > 0 && block_steps % 24 == 0 {
                let next_speed = (current_speed + 6.0).min(target_speed);
                let next_reload = compute_timer_reload(next_speed * spm);
                let op_bytes = if next_reload >= 0xF000 { 2 } else { 8 };
                if next_reload != last_reload && payload.len() + op_bytes < payload_cap {
                    push_timer_update(&mut payload, dir_byte, next_reload);
                    current_speed = next_speed;
                    last_reload = next_reload;
                    continue;
                }
            }
            payload.push(step_bit);
            block_steps += 1;
        }

        let ended_here = block_steps == 0 || payload.len() < payload_cap;
        if ended_here {
            if payload.len() >= payload_cap {
                payload.truncate(payload_cap - 1);
            }
            payload.push(0x78);
        }

        let block = frame_motion_block(&payload, V2XX_CUT_BLOCK_LEN)?;
        verify_motion_block(&block)?;

        link.bulk_write(&block)?;
        let ack_raw = link.bulk_read_exact(6, CONTINUOUS_JOG_IO_TIMEOUT)?;
        let ack = V2xxMotionAck6::decode(&ack_raw)?;
        steps_emitted = steps_emitted.saturating_add(block_steps as u32);
        block_index = block_index.saturating_add(1);

        let in4 = (ack.inputs_low & input_bits::IN4_STOP) != 0;
        if let Ok(mut guard) = telemetry.lock() {
            guard.inputs_low = ack.inputs_low;
            guard.inputs_high = ack.inputs_high;
            guard.in4_stop = in4;
        }
        if ended_here {
            break;
        }
        if in4 {
            stop_flag.store(true, Ordering::SeqCst);
            let end_blk = build_immediate_end_block()?;
            let _ = link.bulk_write(&end_blk);
            let _ = link.bulk_read_exact(6, IO_TIMEOUT);
            break;
        }

        // Keep 2-3 blocks queued in the 8-slot ring buffer (`free_slots` ~5..6):
        // NEVER starve the FIFO, while keeping release-to-stop latency crisp (~100-180 ms).
        if ack.free_slots <= 5 {
            let block_ms = ((f64::from(u32::try_from(block_steps).unwrap_or(180))
                / (current_speed * spm))
                * 1000.0)
                .round() as u64;
            let wait_ms = (block_ms / 2).clamp(10, 60);
            let mut waited = 0_u64;
            while waited < wait_ms && !stop_flag.load(Ordering::SeqCst) && !lease_expired() {
                thread::sleep(Duration::from_millis(5));
                waited += 5;
            }
        }
    }

    let _ = await_completion_and_idle(link, telemetry)?;
    if let Ok(mut guard) = telemetry.lock() {
        guard.moving = false;
        guard.continuous_axis = None;
        if stopped_by_lease_expiry {
            guard.last_error = Some(
                "jog continu arrêté automatiquement : bail client expiré (perte/gel interface)"
                    .to_owned(),
            );
        }
    }
    Ok(())
}

pub(crate) fn set_active_op(telemetry: &Arc<Mutex<LiveV2xxTelemetry>>, label: Option<&str>) {
    if let Ok(mut guard) = telemetry.lock() {
        guard.moving = label.is_some();
        guard.active_operation = label.map(ToOwned::to_owned);
    }
}

fn prepare_stream_with_len<L: V2xxByteLink>(
    link: &mut L,
    block_len: usize,
) -> Result<V2xxStatus50, ProtocolError> {
    let payload_len = u16::try_from(block_len.saturating_sub(1)).map_err(|_| {
        ProtocolError::InvalidFrameLength {
            context: "prepare_stream_with_len",
            expected: V2XX_CUT_BLOCK_LEN,
            actual: block_len,
        }
    })?;
    let st_f9 = exchange_st50(
        link,
        &V2xxControlCommand::SetStreamBlockSize { payload_len },
    )?;
    if st_f9.outputs_low != 0 {
        return Err(ProtocolError::PreFlightSafetyBlocked(format!(
            "sorties non nulles après 0xF9 : OUT=0x{:02X}",
            st_f9.outputs_low
        )));
    }
    if st_f9.in4_stop_triggered() {
        return Err(ProtocolError::PreFlightSafetyBlocked(
            "bouton Stop (IN4) actif — flux refusé".to_owned(),
        ));
    }
    // Exact SB3 pre-stream CP210x PURGE RX FIFO (`bReq=0x12, wVal=0x0008`).
    link.vendor_out(0x12, 0x0008, &[])?;
    Ok(st_f9)
}

/// Builds the exact `M2`-verified termination block sent after a hardware input trigger:
/// `[0x00; block_len - 2, 0x78, 0x78]` (checksum == `0x78`).
fn build_trigger_end_block(block_len: usize) -> Result<Vec<u8>, ProtocolError> {
    let mut payload = vec![0_u8; block_len.saturating_sub(1)];
    if let Some(last) = payload.last_mut() {
        *last = 0x78;
    }
    frame_motion_block(&payload, block_len)
}

fn write_hardware_axis_steps<L: V2xxByteLink>(
    link: &mut L,
    steps: [i32; 3],
    telemetry: &Arc<Mutex<LiveV2xxTelemetry>>,
) -> Result<V2xxStatus50, ProtocolError> {
    let st = exchange_st50(
        link,
        &V2xxControlCommand::WriteAxisPositions([steps[0], steps[1], steps[2], 0, 0, 0, 0, 0]),
    )?;
    let st_verify = exchange_st50(link, &V2xxControlCommand::PollStatus)?;
    if let Ok(mut guard) = telemetry.lock() {
        guard.apply_st50(&st_verify);
    }
    let _ = st;
    if st_verify.axis_steps != steps {
        return Err(ProtocolError::PreFlightSafetyBlocked(format!(
            "relecture 0x81 incohérente : écrit {steps:?}, relu {:?}",
            st_verify.axis_steps
        )));
    }
    Ok(st_verify)
}

struct SeekInputSpec {
    axis: ConstrainedAxis,
    dir: i8,
    expected_low: u8,
    mask_low: u8,
    block_len: usize,
    speed_mm_s: f64,
    max_travel_mm: f64,
    sensor_name: &'static str,
}

/// Executes a hardware-armed seek until `(ST50[1] ^ expected_low) & mask_low != 0`.
///
/// Faithfully reproduces the `M2`-confirmed V2xx stop-on-input protocol (`02` & `07`):
/// verifies sensor is NOT already active, streams armed `0x40` blocks, sends the `0x78`
/// termination block the instant `ACK6[2]` shows the trigger, and returns the exact `ST50`.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::too_many_lines
)]
fn execute_seek_until_input<L: V2xxByteLink>(
    link: &mut L,
    spec: &SeekInputSpec,
    stop_flag: &Arc<AtomicBool>,
    telemetry: &Arc<Mutex<LiveV2xxTelemetry>>,
) -> Result<V2xxStatus50, ProtocolError> {
    let st_pre = prepare_stream_with_len(link, spec.block_len)?;
    if ((st_pre.inputs_low ^ spec.expected_low) & spec.mask_low) != 0 {
        return Err(ProtocolError::PreFlightSafetyBlocked(format!(
            "capteur {} déjà déclenché avant départ (IN_lo=0x{:02X})",
            spec.sensor_name, st_pre.inputs_low
        )));
    }

    let spm = spec.axis.steps_per_mm();
    let max_steps = (spec.max_travel_mm * spm).round().max(1.0) as u32;
    let dir_byte = if spec.dir > 0 {
        spec.axis.dir_bit_positive()
    } else {
        0x00
    };
    let step_bit = spec.axis.step_bit();
    let payload_cap = spec.block_len - 1;
    let start_speed = spec.speed_mm_s.clamp(3.5, MANUAL_START_SPEED_MM_S);
    let target_speed = spec.speed_mm_s.max(3.5);

    let mut steps_emitted = 0_u32;
    let mut block_index = 0_u32;
    let mut current_speed = start_speed;
    let mut last_reload = 0_u16;
    let mut triggered = false;
    let mut aborted = false;

    while steps_emitted < max_steps {
        if stop_flag.load(Ordering::SeqCst) {
            aborted = true;
            break;
        }

        let mut payload = Vec::with_capacity(payload_cap);
        if block_index == 0 {
            payload.extend_from_slice(&[0x74, 0x00]);
            let r0 = compute_timer_reload(current_speed * spm);
            let h_reload = r0.min(0xEFFF);
            let [h_hi, h_lo] = h_reload.to_be_bytes();
            payload.extend_from_slice(&[
                0x40,
                dir_byte,
                0x00,
                spec.expected_low,
                0x00,
                spec.mask_low,
                h_hi,
                h_lo,
            ]);
            if r0 >= 0xF000 {
                let [r_hi, r_lo] = r0.to_be_bytes();
                payload.push(0x60 | (r_hi & 0x0F));
                payload.push(r_lo);
            }
            last_reload = r0;
        }

        let remaining = (max_steps - steps_emitted) as usize;
        let mut block_steps = 0_usize;
        while payload.len() < payload_cap && block_steps < remaining {
            if current_speed < target_speed && block_steps > 0 && block_steps % 24 == 0 {
                let next_speed = (current_speed + 4.0).min(target_speed);
                let next_reload = compute_timer_reload(next_speed * spm);
                let op_bytes = if next_reload >= 0xF000 { 2 } else { 8 };
                if next_reload != last_reload && payload.len() + op_bytes < payload_cap {
                    if next_reload >= 0xF000 {
                        let [r_hi, r_lo] = next_reload.to_be_bytes();
                        payload.push(0x60 | (r_hi & 0x0F));
                        payload.push(r_lo);
                    } else {
                        let [h_hi, h_lo] = next_reload.to_be_bytes();
                        payload.extend_from_slice(&[
                            0x40,
                            dir_byte,
                            0x00,
                            spec.expected_low,
                            0x00,
                            spec.mask_low,
                            h_hi,
                            h_lo,
                        ]);
                    }
                    current_speed = next_speed;
                    last_reload = next_reload;
                    continue;
                }
            }
            payload.push(step_bit);
            block_steps += 1;
        }

        let reached_budget = steps_emitted + (block_steps as u32) >= max_steps;
        if reached_budget {
            if payload.len() >= payload_cap {
                payload.truncate(payload_cap - 1);
            }
            payload.push(0x78);
        }

        let block = frame_motion_block(&payload, spec.block_len)?;
        verify_motion_block(&block)?;
        link.bulk_write(&block)?;
        let ack_raw = link.bulk_read_exact(6, CONTINUOUS_JOG_IO_TIMEOUT)?;
        let ack = V2xxMotionAck6::decode(&ack_raw)?;
        steps_emitted = steps_emitted.saturating_add(block_steps as u32);
        block_index = block_index.saturating_add(1);

        let in4 = (ack.inputs_low & input_bits::IN4_STOP) != 0;
        let sensor_hit = ((ack.inputs_low ^ spec.expected_low) & spec.mask_low) != 0;
        if let Ok(mut guard) = telemetry.lock() {
            guard.inputs_low = ack.inputs_low;
            guard.inputs_high = ack.inputs_high;
            guard.in4_stop = in4;
            guard.in1_z_plate = (ack.inputs_low & input_bits::IN1_Z_PLATE) != 0;
            guard.in2_x_prox = (ack.inputs_low & input_bits::IN2_X_PROX) != 0;
            guard.in3_y_prox = (ack.inputs_low & input_bits::IN3_Y_PROX) != 0;
        }

        if in4 {
            stop_flag.store(true, Ordering::SeqCst);
            if !reached_budget {
                let end_blk = build_trigger_end_block(spec.block_len)?;
                let _ = link.bulk_write(&end_blk);
                let _ = link.bulk_read_exact(6, IO_TIMEOUT);
            }
            aborted = true;
            break;
        }
        if sensor_hit {
            if !reached_budget {
                let end_blk = build_trigger_end_block(spec.block_len)?;
                link.bulk_write(&end_blk)?;
                let end_ack_raw = link.bulk_read_exact(6, IO_TIMEOUT)?;
                let _ = V2xxMotionAck6::decode(&end_ack_raw)?;
            }
            triggered = true;
            break;
        }
        if reached_budget {
            break;
        }

        // Keep 2-3 blocks queued (`free_slots >= 5`) so hardware stops immediately on contact.
        if ack.free_slots <= 5 {
            let block_ms = ((f64::from(u32::try_from(block_steps).unwrap_or(120))
                / (current_speed * spm))
                * 1000.0)
                .round() as u64;
            let wait_ms = (block_ms / 2).clamp(8, 50);
            let mut waited = 0_u64;
            while waited < wait_ms && !stop_flag.load(Ordering::SeqCst) {
                thread::sleep(Duration::from_millis(5));
                waited += 5;
            }
        }
    }

    if aborted && block_index > 0 && steps_emitted < max_steps {
        // Ensure clean termination if stop_flag fired right at loop top.
        let end_blk = build_trigger_end_block(spec.block_len)?;
        let _ = link.bulk_write(&end_blk);
        let _ = link.bulk_read_exact(6, IO_TIMEOUT);
    }

    let st_complete = await_completion_and_idle(link, telemetry)?;
    let final_triggered =
        triggered || ((st_complete.inputs_low ^ spec.expected_low) & spec.mask_low) != 0;

    if aborted {
        return Err(ProtocolError::PreFlightSafetyBlocked(format!(
            "recherche capteur {} interrompue par Stop",
            spec.sensor_name
        )));
    }
    if !final_triggered {
        return Err(ProtocolError::PreFlightSafetyBlocked(format!(
            "course maximale ({:.1} mm) atteinte sans contact du capteur {}",
            spec.max_travel_mm, spec.sensor_name
        )));
    }
    Ok(st_complete)
}

#[allow(
    clippy::cast_possible_truncation,
    clippy::too_many_lines,
    clippy::similar_names
)]
fn execute_home_xy<L: V2xxByteLink>(
    link: &mut L,
    cfg: HomeXyConfig,
    stop_flag: &Arc<AtomicBool>,
    telemetry: &Arc<Mutex<LiveV2xxTelemetry>>,
) -> Result<(), ProtocolError> {
    if let Ok(mut guard) = telemetry.lock() {
        guard.moving = true;
        guard.continuous_axis = None;
        guard.homing_xy_completed = false;
        guard.homing_xy_repeatability_mm = None;
        guard.last_error = None;
    }

    let backoff_steps = (cfg.backoff_mm * STEPS_PER_MM_XY).round() as i32;

    // --- 1. Home X on IN2 (active HIGH, mask 0x20) ---
    set_active_op(
        telemetry,
        Some("Référencement X — approche rapide (IN2)..."),
    );
    let st_x1 = execute_seek_until_input(
        link,
        &SeekInputSpec {
            axis: ConstrainedAxis::X,
            dir: -1,
            expected_low: 0x00,
            mask_low: input_bits::IN2_X_PROX,
            block_len: V2XX_CUT_BLOCK_LEN,
            speed_mm_s: cfg.fast_speed_mm_s,
            max_travel_mm: cfg.max_x_travel_mm,
            sensor_name: "IN2 (prox X)",
        },
        stop_flag,
        telemetry,
    )?;
    let _ = write_hardware_axis_steps(
        link,
        [
            cfg.x_sensor_offset_steps,
            st_x1.axis_steps[1],
            st_x1.axis_steps[2],
        ],
        telemetry,
    )?;

    set_active_op(telemetry, Some("Référencement X — recul +25,4 mm..."));
    execute_move_segments(
        link,
        &[ManualMoveSegment {
            delta_steps: [backoff_steps, 0, 0],
            cruise_speed_mm_s: 25.0,
        }],
        stop_flag,
        telemetry,
    )?;

    set_active_op(
        telemetry,
        Some("Référencement X — passe lente de précision..."),
    );
    let st_x2 = execute_seek_until_input(
        link,
        &SeekInputSpec {
            axis: ConstrainedAxis::X,
            dir: -1,
            expected_low: 0x00,
            mask_low: input_bits::IN2_X_PROX,
            block_len: V2XX_CUT_BLOCK_LEN,
            speed_mm_s: cfg.slow_speed_mm_s,
            max_travel_mm: cfg.backoff_mm + 15.0,
            sensor_name: "IN2 (prox X passe 2)",
        },
        stop_flag,
        telemetry,
    )?;
    let x_repeat_mm =
        f64::from((st_x2.axis_steps[0] - cfg.x_sensor_offset_steps).abs()) / STEPS_PER_MM_XY;
    let _ = write_hardware_axis_steps(
        link,
        [
            cfg.x_sensor_offset_steps,
            st_x2.axis_steps[1],
            st_x2.axis_steps[2],
        ],
        telemetry,
    )?;
    if cfg.x_sensor_offset_steps != 0 {
        set_active_op(telemetry, Some("Référencement X — retour à X = 0,00 mm..."));
        execute_move_segments(
            link,
            &[ManualMoveSegment {
                delta_steps: [-cfg.x_sensor_offset_steps, 0, 0],
                cruise_speed_mm_s: 15.0,
            }],
            stop_flag,
            telemetry,
        )?;
    }

    // --- 2. Home Y on IN3 (active HIGH, mask 0x40) ---
    set_active_op(
        telemetry,
        Some("Référencement Y — approche rapide (IN3)..."),
    );
    let st_y1 = execute_seek_until_input(
        link,
        &SeekInputSpec {
            axis: ConstrainedAxis::Y,
            dir: -1,
            expected_low: 0x00,
            mask_low: input_bits::IN3_Y_PROX,
            block_len: V2XX_CUT_BLOCK_LEN,
            speed_mm_s: cfg.fast_speed_mm_s,
            max_travel_mm: cfg.max_y_travel_mm,
            sensor_name: "IN3 (prox Y)",
        },
        stop_flag,
        telemetry,
    )?;
    let _ = write_hardware_axis_steps(
        link,
        [
            st_y1.axis_steps[0],
            cfg.y_sensor_offset_steps,
            st_y1.axis_steps[2],
        ],
        telemetry,
    )?;

    set_active_op(telemetry, Some("Référencement Y — recul +25,4 mm..."));
    execute_move_segments(
        link,
        &[ManualMoveSegment {
            delta_steps: [0, backoff_steps, 0],
            cruise_speed_mm_s: 25.0,
        }],
        stop_flag,
        telemetry,
    )?;

    set_active_op(
        telemetry,
        Some("Référencement Y — passe lente de précision..."),
    );
    let st_y2 = execute_seek_until_input(
        link,
        &SeekInputSpec {
            axis: ConstrainedAxis::Y,
            dir: -1,
            expected_low: 0x00,
            mask_low: input_bits::IN3_Y_PROX,
            block_len: V2XX_CUT_BLOCK_LEN,
            speed_mm_s: cfg.slow_speed_mm_s,
            max_travel_mm: cfg.backoff_mm + 15.0,
            sensor_name: "IN3 (prox Y passe 2)",
        },
        stop_flag,
        telemetry,
    )?;
    let y_repeat_mm =
        f64::from((st_y2.axis_steps[1] - cfg.y_sensor_offset_steps).abs()) / STEPS_PER_MM_XY;
    let _ = write_hardware_axis_steps(
        link,
        [
            st_y2.axis_steps[0],
            cfg.y_sensor_offset_steps,
            st_y2.axis_steps[2],
        ],
        telemetry,
    )?;
    if cfg.y_sensor_offset_steps != 0 {
        set_active_op(telemetry, Some("Référencement Y — retour à Y = 0,00 mm..."));
        execute_move_segments(
            link,
            &[ManualMoveSegment {
                delta_steps: [0, -cfg.y_sensor_offset_steps, 0],
                cruise_speed_mm_s: 15.0,
            }],
            stop_flag,
            telemetry,
        )?;
    }

    if let Ok(mut guard) = telemetry.lock() {
        guard.moving = false;
        guard.active_operation = None;
        guard.homing_xy_completed = true;
        guard.homing_xy_repeatability_mm = Some([x_repeat_mm, y_repeat_mm]);
    }
    Ok(())
}

#[allow(clippy::cast_possible_truncation, clippy::too_many_lines)]
fn execute_probe_z<L: V2xxByteLink>(
    link: &mut L,
    op_id: u64,
    cfg: ProbeZConfig,
    stop_flag: &Arc<AtomicBool>,
    telemetry: &Arc<Mutex<LiveV2xxTelemetry>>,
) -> Result<(), ProtocolError> {
    if let Ok(mut guard) = telemetry.lock() {
        guard.moving = true;
        guard.continuous_axis = None;
        guard.z_probe_completed = false;
        guard.z_probe_completed_op_id = None;
        guard.z_probe_repeatability_mm = None;
        guard.z_probe_plate_reminder = false;
        guard.last_error = None;
    }

    let plate_steps = (cfg.plate_thickness_mm * STEPS_PER_MM_Z).round() as i32;
    let inter_retract_steps = (cfg.inter_touch_retract_mm * STEPS_PER_MM_Z).round() as i32;
    let final_retract_steps =
        ((cfg.retract_height_mm - cfg.plate_thickness_mm).max(5.0) * STEPS_PER_MM_Z).round() as i32;

    // --- Touch 1 (128 B blocks, armed on IN1 active LOW: exp_lo=0x10, mask_lo=0x10) ---
    set_active_op(telemetry, Some("Palpage Z — touche 1/2 (platine IN1)..."));
    let st_z1 = execute_seek_until_input(
        link,
        &SeekInputSpec {
            axis: ConstrainedAxis::Z,
            dir: -1,
            expected_low: input_bits::IN1_Z_PLATE,
            mask_low: input_bits::IN1_Z_PLATE,
            block_len: V2XX_PROBE_BLOCK_LEN,
            speed_mm_s: cfg.fast_speed_mm_s,
            max_travel_mm: cfg.max_travel_mm,
            sensor_name: "IN1 (platine Z)",
        },
        stop_flag,
        telemetry,
    )?;

    // Set Z hardware counter to plate thickness (e.g. 289 steps = 3.20 mm), preserving X & Y!
    let _ = write_hardware_axis_steps(
        link,
        [st_z1.axis_steps[0], st_z1.axis_steps[1], plate_steps],
        telemetry,
    )?;

    // Retract between touches so IN1 releases cleanly back to 1.
    set_active_op(telemetry, Some("Palpage Z — dégagement intermédiaire..."));
    execute_move_segments(
        link,
        &[ManualMoveSegment {
            delta_steps: [0, 0, inter_retract_steps],
            cruise_speed_mm_s: 15.0,
        }],
        stop_flag,
        telemetry,
    )?;

    // --- Touch 2 (ultra-slow precision confirmation + mandatory repeatability check < 0.2 mm) ---
    set_active_op(telemetry, Some("Palpage Z — touche 2/2 (vérification)..."));
    let st_z2 = execute_seek_until_input(
        link,
        &SeekInputSpec {
            axis: ConstrainedAxis::Z,
            dir: -1,
            expected_low: input_bits::IN1_Z_PLATE,
            mask_low: input_bits::IN1_Z_PLATE,
            block_len: V2XX_PROBE_BLOCK_LEN,
            speed_mm_s: cfg.slow_speed_mm_s,
            max_travel_mm: cfg.inter_touch_retract_mm + 5.0,
            sensor_name: "IN1 (platine Z touche 2)",
        },
        stop_flag,
        telemetry,
    )?;

    let diff_mm = f64::from((st_z2.axis_steps[2] - plate_steps).abs()) / STEPS_PER_MM_Z;
    if diff_mm >= cfg.max_repeatability_mm {
        // Safely retract before returning repeatability failure!
        let _ = execute_move_segments(
            link,
            &[ManualMoveSegment {
                delta_steps: [0, 0, inter_retract_steps],
                cruise_speed_mm_s: 15.0,
            }],
            stop_flag,
            telemetry,
        );
        return Err(ProtocolError::PreFlightSafetyBlocked(format!(
            "répétabilité palpage Z insuffisante : écart {diff_mm:.3} mm >= {:.2} mm entre touche 1 et touche 2 — Z0 NON validé",
            cfg.max_repeatability_mm
        )));
    }

    // Write final exact Z = plate_thickness (preserving X & Y!) then retract cleanly to SafeZ.
    let _ = write_hardware_axis_steps(
        link,
        [st_z2.axis_steps[0], st_z2.axis_steps[1], plate_steps],
        telemetry,
    )?;

    set_active_op(telemetry, Some("Palpage Z — remontée dégagement SafeZ..."));
    execute_move_segments(
        link,
        &[ManualMoveSegment {
            delta_steps: [0, 0, final_retract_steps],
            cruise_speed_mm_s: 20.0,
        }],
        stop_flag,
        telemetry,
    )?;

    if let Ok(mut guard) = telemetry.lock() {
        guard.moving = false;
        guard.active_operation = None;
        guard.z_probe_completed = true;
        guard.z_probe_completed_op_id = Some(op_id);
        guard.z_probe_repeatability_mm = Some(diff_mm);
        guard.z_probe_plate_reminder = true;
    }
    Ok(())
}
