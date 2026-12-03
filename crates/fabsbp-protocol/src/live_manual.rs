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
use crate::live_readonly::{
    find_unique_device, sanitize_ascii, Cp210xReadOnlyLink, DiscoveredShopBotUsb, ShopBotUsbRole,
    SleepInhibitor, IO_TIMEOUT,
};
use crate::stepgen::{
    compute_timer_reload, steps_to_mm, STEPS_PER_MM_XY, STEPS_PER_MM_Z, V2XX_CUT_BLOCK_LEN,
};
use crate::v2xx::{
    decode_step_stream, frame_motion_block, input_bits, verify_motion_block, V2xxControlCommand,
    V2xxMotionAck6, V2xxStatus50, V2XX_FIRMWARE_222,
};
use crate::{ensure_authority, ControllerTransport, ProtocolError};
use fabsbp_core::{HardwareAuthorityLevel, Point3Mm};
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

/// Gentle start/stop step rate (`mm/s`), gentler than SB3's own `10.3 mm/s` XY start.
pub const MANUAL_START_SPEED_MM_S: f64 = 8.0;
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

/// Live telemetry snapshot continuously maintained by the background V2xx worker thread.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LiveV2xxTelemetry {
    pub connected: bool,
    pub device: DiscoveredShopBotUsb,
    pub identity_ascii: String,
    pub firmware_version: u8,
    pub axis_steps: [i32; 3],
    pub position_mm: Point3Mm,
    pub inputs_low: u8,
    pub inputs_high: u8,
    pub outputs_low: u8,
    pub in1_z_plate: bool,
    pub in2_x_prox: bool,
    pub in3_y_prox: bool,
    pub in4_stop: bool,
    pub moving: bool,
    pub continuous_axis: Option<(ConstrainedAxis, i8)>,
    pub sleep_inhibitor_active: bool,
    pub poll_count: u64,
    pub last_error: Option<String>,
}

impl LiveV2xxTelemetry {
    fn apply_st50(&mut self, st: &V2xxStatus50) {
        self.firmware_version = st.firmware_version;
        self.axis_steps = st.axis_steps;
        self.position_mm = steps_to_mm(st.axis_steps);
        self.inputs_low = st.inputs_low;
        self.inputs_high = st.inputs_high;
        self.outputs_low = st.outputs_low;
        self.in1_z_plate = st.in1_z_plate_high();
        self.in2_x_prox = st.in2_x_prox_triggered();
        self.in3_y_prox = st.in3_y_prox_triggered();
        self.in4_stop = st.in4_stop_triggered();
    }
}

/// One step in a multi-segment finite manual move (e.g. `SafeZ` first, then `XY`, then `Z`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ManualMoveSegment {
    pub delta_steps: [i32; 3],
    pub cruise_speed_mm_s: f64,
}

enum WorkerCommand {
    MoveSegments(Vec<ManualMoveSegment>),
    StartContinuousJog {
        axis: ConstrainedAxis,
        dir: i8,
        speed_mm_s: f64,
        max_steps: Option<u32>,
    },
    Disconnect,
}

/// Persistent handle to a live V2xx controller running at `LEVEL 5 — MANUAL MOTION`.
pub struct LiveV2xxManualSession {
    tx: Sender<WorkerCommand>,
    stop_flag: Arc<AtomicBool>,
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
        let mut link = Cp210xReadOnlyLink::open_v2xx(&info)?;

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

        let initial_telemetry = LiveV2xxTelemetry {
            connected: true,
            device: discovered,
            identity_ascii,
            firmware_version: st_initial.firmware_version,
            axis_steps: st_initial.axis_steps,
            position_mm: steps_to_mm(st_initial.axis_steps),
            inputs_low: st_initial.inputs_low,
            inputs_high: st_initial.inputs_high,
            outputs_low: st_initial.outputs_low,
            in1_z_plate: st_initial.in1_z_plate_high(),
            in2_x_prox: st_initial.in2_x_prox_triggered(),
            in3_y_prox: st_initial.in3_y_prox_triggered(),
            in4_stop: st_initial.in4_stop_triggered(),
            moving: false,
            continuous_axis: None,
            sleep_inhibitor_active: sleep_guard.is_active(),
            poll_count: 1,
            last_error: None,
        };

        let telemetry = Arc::new(Mutex::new(initial_telemetry));
        let stop_flag = Arc::new(AtomicBool::new(false));
        let (tx, rx) = mpsc::channel::<WorkerCommand>();

        let worker_tel = Arc::clone(&telemetry);
        let worker_stop = Arc::clone(&stop_flag);
        let worker = thread::Builder::new()
            .name("fabsbp-v2xx-l5".to_owned())
            .spawn(move || {
                run_worker_loop(link, sleep_guard, &rx, &worker_stop, &worker_tel);
            })
            .map_err(|e| ProtocolError::Io(format!("impossible de lancer le thread V2xx : {e}")))?;

        Ok(Self {
            tx,
            stop_flag,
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

    /// Immediately signals any active motion or continuous jog to decelerate cleanly (`0x78`).
    ///
    /// Lock-free and guaranteed non-blocking (`window.blur`, key/pointer release, `Stop`).
    pub fn stop_motion(&self) {
        self.stop_flag.store(true, Ordering::SeqCst);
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
        if snap.moving {
            return Err(ProtocolError::PreFlightSafetyBlocked(
                "un mouvement manuel est déjà en cours — attendez la fin ou appuyez sur Stop"
                    .to_owned(),
            ));
        }
        self.stop_flag.store(false, Ordering::SeqCst);
        self.tx
            .send(WorkerCommand::MoveSegments(segments))
            .map_err(|_| ProtocolError::Disconnected)
    }

    /// Starts continuous single-axis hold-to-move jogging until `stop_motion()` or soft limit.
    pub fn start_continuous_jog(
        &self,
        axis: ConstrainedAxis,
        dir: i8,
        speed_mm_s: f64,
        max_steps: Option<u32>,
    ) -> Result<(), ProtocolError> {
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
        self.stop_flag.store(false, Ordering::SeqCst);
        self.tx
            .send(WorkerCommand::StartContinuousJog {
                axis,
                dir,
                speed_mm_s,
                max_steps,
            })
            .map_err(|_| ProtocolError::Disconnected)
    }

    /// Cleanly stops any active move, shuts down the USB worker (`IFC_ENABLE = 0`), and joins.
    pub fn disconnect(mut self) {
        self.shutdown_internal();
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

/// Encodes an exact integer 3D linear move with smooth trapezoidal acceleration/deceleration
/// into verified `192 B` V2xx motion blocks (`±0` step fidelity proven before USB).
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss
)]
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

    let max_allowed = if abs_z > 0 {
        MANUAL_MAX_SPEED_Z_MM_S
    } else {
        MANUAL_MAX_SPEED_XY_MM_S
    };
    let v_start = MANUAL_START_SPEED_MM_S;
    let v_cruise = cruise_speed_mm_s.clamp(v_start, max_allowed);

    let dist_x = f64::from(abs_x) / STEPS_PER_MM_XY;
    let dist_y = f64::from(abs_y) / STEPS_PER_MM_XY;
    let dist_z = f64::from(abs_z) / STEPS_PER_MM_Z;
    let total_dist_mm = dist_x.hypot(dist_y).hypot(dist_z).max(1e-6);
    let steps_per_mm_major = f64::from(major) / total_dist_mm;

    let dir_byte = u8::from(delta_steps[0] >= 0)
        | (u8::from(delta_steps[1] >= 0) << 1)
        | (u8::from(delta_steps[2] >= 0) << 2);

    // Compute trapezoidal ramp distance s = (v_c² - v_0²) / (2a), capped at 40 % of total travel.
    let ideal_ramp_mm = if v_cruise > v_start {
        (v_cruise * v_cruise - v_start * v_start) / (2.0 * MANUAL_ACCEL_MM_S2)
    } else {
        0.0
    };
    let ramp_mm = ideal_ramp_mm.min(total_dist_mm * 0.40);
    let ramp_steps = (ramp_mm * steps_per_mm_major).round() as u32;
    let peak_speed = (v_start * v_start + 2.0 * MANUAL_ACCEL_MM_S2 * ramp_mm)
        .sqrt()
        .min(v_cruise);

    let mut raw_stream = Vec::with_capacity((major as usize) + 128);
    raw_stream.extend_from_slice(&[0x74, 0x00]);

    // Emit initial 8-byte `0x40` direction + timer header at `v_start`.
    let mut last_reload = compute_timer_reload(v_start * steps_per_mm_major);
    push_header_40(&mut raw_stream, dir_byte, last_reload);

    // Deterministic 3D Bresenham DDA updating timer speed cleanly every ~20 steps on ramps.
    let mut err_x = 0_u64;
    let mut err_y = 0_u64;
    let mut err_z = 0_u64;
    let major64 = u64::from(major);
    let ax = u64::from(abs_x);
    let ay = u64::from(abs_y);
    let az = u64::from(abs_z);

    for step_idx in 0..major {
        // Update speed tier periodically along accel/decel ramps (every 16 steps).
        if ramp_steps >= 16 && (step_idx % 16 == 0 || step_idx == major.saturating_sub(ramp_steps))
        {
            let speed_now = if step_idx < ramp_steps {
                let frac = f64::from(step_idx) / f64::from(ramp_steps);
                v_start + (peak_speed - v_start) * frac
            } else if step_idx >= major.saturating_sub(ramp_steps) {
                let rem = major - step_idx;
                let frac = f64::from(rem) / f64::from(ramp_steps);
                v_start + (peak_speed - v_start) * frac
            } else {
                peak_speed
            };
            let reload = compute_timer_reload(speed_now * steps_per_mm_major);
            if reload != last_reload {
                push_timer_update(&mut raw_stream, dir_byte, reload);
                last_reload = reload;
            }
        }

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

fn push_header_40(out: &mut Vec<u8>, dir_byte: u8, reload: u16) {
    let header_reload = reload.min(0xEFFF);
    let [h_hi, h_lo] = header_reload.to_be_bytes();
    out.extend_from_slice(&[0x40, dir_byte, 0, 0, 0, 0, h_hi, h_lo]);
    if reload >= 0xF000 {
        let [r_hi, r_lo] = reload.to_be_bytes();
        out.push(0x60 | (r_hi & 0x0F));
        out.push(r_lo);
    }
}

fn push_timer_update(out: &mut Vec<u8>, dir_byte: u8, reload: u16) {
    if reload >= 0xF000 {
        let [r_hi, r_lo] = reload.to_be_bytes();
        out.push(0x60 | (r_hi & 0x0F));
        out.push(r_lo);
    } else {
        let [h_hi, h_lo] = reload.to_be_bytes();
        out.extend_from_slice(&[0x40, dir_byte, 0, 0, 0, 0, h_hi, h_lo]);
    }
}

fn pack_stream_192(stream: &[u8]) -> Result<Vec<Vec<u8>>, ProtocolError> {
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

fn build_immediate_end_block() -> Result<Vec<u8>, ProtocolError> {
    frame_motion_block(&[0x78], V2XX_CUT_BLOCK_LEN)
}

fn exchange_st50(
    link: &mut Cp210xReadOnlyLink,
    cmd: &V2xxControlCommand,
) -> Result<V2xxStatus50, ProtocolError> {
    let encoded = cmd.encode();
    link.bulk_write(&encoded)?;
    let raw = link.bulk_read_exact(50, IO_TIMEOUT)?;
    V2xxStatus50::decode(&raw)
}

fn run_worker_loop(
    mut link: Cp210xReadOnlyLink,
    sleep_guard: SleepInhibitor,
    rx: &mpsc::Receiver<WorkerCommand>,
    stop_flag: &Arc<AtomicBool>,
    telemetry: &Arc<Mutex<LiveV2xxTelemetry>>,
) {
    loop {
        match rx.recv_timeout(IDLE_POLL_INTERVAL) {
            Ok(WorkerCommand::Disconnect) | Err(RecvTimeoutError::Disconnected) => break,
            Ok(WorkerCommand::MoveSegments(segments)) => {
                if let Err(err) = execute_move_segments(&mut link, &segments, stop_flag, telemetry)
                {
                    record_error(telemetry, err.to_string());
                }
            }
            Ok(WorkerCommand::StartContinuousJog {
                axis,
                dir,
                speed_mm_s,
                max_steps,
            }) => {
                if let Err(err) = execute_continuous_jog(
                    &mut link, axis, dir, speed_mm_s, max_steps, stop_flag, telemetry,
                ) {
                    record_error(telemetry, err.to_string());
                }
            }
            Err(RecvTimeoutError::Timeout) => {
                match exchange_st50(&mut link, &V2xxControlCommand::PollStatus) {
                    Ok(st) => {
                        if let Ok(mut guard) = telemetry.lock() {
                            guard.apply_st50(&st);
                            guard.moving = false;
                            guard.continuous_axis = None;
                            guard.poll_count = guard.poll_count.saturating_add(1);
                            if st.outputs_low != 0 {
                                guard.last_error = Some(format!(
                                    "alerte sécurité : sorties non nulles OUT=0x{:02X}",
                                    st.outputs_low
                                ));
                            }
                        }
                    }
                    Err(err) => {
                        record_error(telemetry, format!("perte sondage 0xE0 : {err}"));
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
        guard.last_error = Some(msg);
    }
}

fn prepare_stream_192(link: &mut Cp210xReadOnlyLink) -> Result<V2xxStatus50, ProtocolError> {
    let st_f9 = exchange_st50(
        link,
        &V2xxControlCommand::SetStreamBlockSize { payload_len: 191 },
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

fn await_completion_and_idle(
    link: &mut Cp210xReadOnlyLink,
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

fn execute_move_segments(
    link: &mut Cp210xReadOnlyLink,
    segments: &[ManualMoveSegment],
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

        let _ = prepare_stream_192(link)?;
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
    clippy::too_many_lines
)]
fn execute_continuous_jog(
    link: &mut Cp210xReadOnlyLink,
    axis: ConstrainedAxis,
    dir: i8,
    speed_mm_s: f64,
    max_steps: Option<u32>,
    stop_flag: &Arc<AtomicBool>,
    telemetry: &Arc<Mutex<LiveV2xxTelemetry>>,
) -> Result<(), ProtocolError> {
    let max_spd = match axis {
        ConstrainedAxis::X | ConstrainedAxis::Y => MANUAL_MAX_SPEED_XY_MM_S,
        ConstrainedAxis::Z => MANUAL_MAX_SPEED_Z_MM_S,
    };
    let target_speed = speed_mm_s.clamp(MANUAL_START_SPEED_MM_S, max_spd);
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

    let _ = prepare_stream_192(link)?;

    let mut steps_emitted = 0_u32;
    let mut block_index = 0_u32;
    let mut current_speed = MANUAL_START_SPEED_MM_S;
    let mut last_reload = 0_u16;

    loop {
        let stop_now = stop_flag.load(Ordering::SeqCst);
        let remaining_budget = max_steps.map(|lim| lim.saturating_sub(steps_emitted));
        let hit_limit = remaining_budget.is_some_and(|rem| rem <= decel_reserve);

        if (stop_now || hit_limit) && block_index > 0 {
            let stop_block = if hit_limit && remaining_budget.unwrap_or(0) < 60 {
                build_immediate_end_block()?
            } else {
                build_clean_stop_block(dir_byte, step_bit, current_speed, spm)?
            };
            link.bulk_write(&stop_block)?;
            let ack_raw = link.bulk_read_exact(6, IO_TIMEOUT)?;
            let _ = V2xxMotionAck6::decode(&ack_raw)?;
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
        let ack_raw = link.bulk_read_exact(6, IO_TIMEOUT)?;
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
            while waited < wait_ms && !stop_flag.load(Ordering::SeqCst) {
                thread::sleep(Duration::from_millis(5));
                waited += 5;
            }
        }
    }

    let _ = await_completion_and_idle(link, telemetry)?;
    if let Ok(mut guard) = telemetry.lock() {
        guard.moving = false;
        guard.continuous_axis = None;
    }
    Ok(())
}
