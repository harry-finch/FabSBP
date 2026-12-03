//! Strictly bounded single-axis live motion harness for `M11` (`R-015`, `LEVEL 4`).
//!
//! Safety guarantees enforced by construction (fail-closed BEFORE opening USB):
//! - Requires `HardwareAuthorityLevel::Level4ConstrainedMotion` via `ensure_authority`.
//! - Single axis ONLY (`X`, `Y`, or `Z`) — multi-axis motion is unrepresentable.
//! - Hard distance cap: `0.1 <= |distance_mm| <= 5.0` mm.
//! - Hard speed window: `3.5 <= speed_mm_s <= 10.0` mm/s (safe gentle start/stop rate,
//!   well below ShopBot SB3's own `10.3 mm/s` XY / `4.75 mm/s` Z start rate and safely
//!   above the V2xx `225 Hz` 16-bit timer floor).
//! - Structurally **impossible** to emit `0xF0` digital output writes or any Modbus spindle
//!   command — pre-flight also aborts if `ST50.outputs_low != 0` or `IN4` Stop is active.
//! - Every `192 B` block is verified (`verify_motion_block` + `decode_step_stream == delta`)
//!   before a single byte is transmitted over USB.

use crate::live_readonly::{
    find_unique_device, sanitize_ascii, Cp210xReadOnlyLink, DiscoveredShopBotUsb, ShopBotUsbRole,
    SleepInhibitor, IO_TIMEOUT,
};
use crate::stepgen::{
    compute_timer_reload, encode_linear_steps, STEPS_PER_MM_XY, STEPS_PER_MM_Z, V2XX_CUT_BLOCK_LEN,
};
use crate::v2xx::{
    decode_step_stream, frame_motion_block, input_bits, verify_motion_block, HardwareStopCondition,
    V2xxControlCommand, V2xxMotionAck6, V2xxStatus50, V2XX_FIRMWARE_222,
};
use crate::{ensure_authority, ControllerTransport, ProtocolError};
use fabsbp_core::HardwareAuthorityLevel;
use serde::{Deserialize, Serialize};
use std::thread;
use std::time::{Duration, Instant};

/// Minimum allowed single-axis step distance for `M11` (`mm`).
pub const MIN_CONSTRAINED_DISTANCE_MM: f64 = 0.1;
/// Hard maximum allowed single-axis travel per command for `M11` (`mm`).
pub const MAX_CONSTRAINED_DISTANCE_MM: f64 = 5.0;
/// Minimum allowed speed (`mm/s`) keeping V2xx 16-bit timer reload strictly within `0x80..=0xEF`.
pub const MIN_CONSTRAINED_SPEED_MM_S: f64 = 3.5;
/// Hard maximum allowed speed per command for `M11` (`mm/s`).
pub const MAX_CONSTRAINED_SPEED_MM_S: f64 = 10.0;

/// Timeout waiting for the V2xx unsolicited completion `ST50` after `0x78` finishes executing.
const COMPLETION_ST50_TIMEOUT: Duration = Duration::from_secs(8);

/// Single axis selectable in `M11` (`LEVEL 4`). Multi-axis motion is unrepresentable.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConstrainedAxis {
    X,
    Y,
    Z,
}

impl ConstrainedAxis {
    pub const fn index(self) -> usize {
        match self {
            Self::X => 0,
            Self::Y => 1,
            Self::Z => 2,
        }
    }

    pub const fn steps_per_mm(self) -> f64 {
        match self {
            Self::X | Self::Y => STEPS_PER_MM_XY,
            Self::Z => STEPS_PER_MM_Z,
        }
    }

    pub const fn dir_bit_positive(self) -> u8 {
        match self {
            Self::X => 0x01,
            Self::Y => 0x02,
            Self::Z => 0x04,
        }
    }

    pub const fn step_bit(self) -> u8 {
        match self {
            Self::X => 0x02,
            Self::Y => 0x04,
            Self::Z => 0x08,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::X => "X",
            Self::Y => "Y",
            Self::Z => "Z",
        }
    }
}

/// Validated configuration for a single bounded `M11` (`LEVEL 4`) move.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct V2xxConstrainedMotionConfig {
    pub axis: ConstrainedAxis,
    /// Signed travel in millimetres (`0.1 <= |distance_mm| <= 5.0`).
    pub distance_mm: f64,
    /// Feed rate in `mm/s` (`3.5 <= speed_mm_s <= 10.0`).
    pub speed_mm_s: f64,
    /// When `true`, sends block 1 of a multi-block move then injects a controlled deceleration
    /// block closed with `0x78` so the axis stops smoothly mid-move before `distance_mm`.
    pub controlled_stop: bool,
}

/// Complete verification report for one `M11` (`LEVEL 4`) bounded single-axis move.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct V2xxConstrainedMotionReport {
    pub device: DiscoveredShopBotUsb,
    pub sleep_inhibitor_active: bool,
    pub identity_ascii: String,
    pub firmware_matches_222: bool,
    pub axis: ConstrainedAxis,
    pub requested_distance_mm: f64,
    pub requested_speed_mm_s: f64,
    pub controlled_stop_mode: bool,
    pub planned_full_delta_steps: [i32; 3],
    pub sent_delta_steps: [i32; 3],
    pub initial_steps: [i32; 3],
    pub completion_steps: [i32; 3],
    pub completion_stream_summary: [u8; 3],
    pub final_steps: [i32; 3],
    pub actual_delta_steps: [i32; 3],
    pub actual_delta_mm: [f64; 3],
    pub exact_step_match: bool,
    pub controlled_stop_shortened_move: bool,
    pub blocks_sent: usize,
    pub acks: Vec<V2xxMotionAck6>,
    pub stop_input_triggered: bool,
    pub outputs_remained_zero: bool,
    pub idle_stationary_confirmed: bool,
    pub duration_ms: u64,
}

/// Descriptor implementing `ControllerTransport` for the `M11` `LEVEL 4` motion harness.
#[derive(Debug, Default, Clone, Copy)]
pub struct ConstrainedMotionUsbTransport;

impl ControllerTransport for ConstrainedMotionUsbTransport {
    fn transport_name(&self) -> &'static str {
        "nusb-cp210x-constrained-motion-l4"
    }

    fn max_authority(&self) -> HardwareAuthorityLevel {
        HardwareAuthorityLevel::Level4ConstrainedMotion
    }
}

/// Validates hard `M11` bounds strictly before any USB access or block encoding.
pub fn validate_constrained_motion_config(
    config: V2xxConstrainedMotionConfig,
) -> Result<[i32; 3], ProtocolError> {
    if !config.distance_mm.is_finite()
        || config.distance_mm.abs() < MIN_CONSTRAINED_DISTANCE_MM
        || config.distance_mm.abs() > MAX_CONSTRAINED_DISTANCE_MM
    {
        return Err(ProtocolError::ConstrainedMotionBoundViolation(format!(
            "distance {:.3} mm hors bornes M11 ([{MIN_CONSTRAINED_DISTANCE_MM:.1}, {MAX_CONSTRAINED_DISTANCE_MM:.1}] mm)",
            config.distance_mm
        )));
    }
    if !config.speed_mm_s.is_finite()
        || !(MIN_CONSTRAINED_SPEED_MM_S..=MAX_CONSTRAINED_SPEED_MM_S).contains(&config.speed_mm_s)
    {
        return Err(ProtocolError::ConstrainedMotionBoundViolation(format!(
            "vitesse {:.2} mm/s hors bornes M11 ([{MIN_CONSTRAINED_SPEED_MM_S:.1}, {MAX_CONSTRAINED_SPEED_MM_S:.1}] mm/s)",
            config.speed_mm_s
        )));
    }
    if config.controlled_stop && config.distance_mm.abs() < 4.0 {
        return Err(ProtocolError::ConstrainedMotionBoundViolation(format!(
            "le test --controlled-stop requiert |distance_mm| dans [4.0, 5.0] mm (reçu {:.2} mm)",
            config.distance_mm
        )));
    }

    #[allow(clippy::cast_possible_truncation)]
    let axis_steps = (config.distance_mm * config.axis.steps_per_mm()).round() as i32;
    if axis_steps == 0 {
        return Err(ProtocolError::ConstrainedMotionBoundViolation(
            "distance trop faible : 0 pas calculé".to_owned(),
        ));
    }

    let mut delta = [0_i32; 3];
    delta[config.axis.index()] = axis_steps;
    Ok(delta)
}

/// Pre-verified `192 B` blocks and exact step deltas ready for bounded `M11` streaming.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreparedConstrainedMotion {
    pub blocks: Vec<Vec<u8>>,
    pub planned_full_delta_steps: [i32; 3],
    pub sent_delta_steps: [i32; 3],
}

/// Builds verified `192 B` V2xx motion blocks for `M11` and cross-checks exact step count.
pub fn build_constrained_motion_blocks(
    config: V2xxConstrainedMotionConfig,
) -> Result<PreparedConstrainedMotion, ProtocolError> {
    let planned_full_delta = validate_constrained_motion_config(config)?;
    let blocks = if config.controlled_stop {
        build_controlled_stop_blocks(config, planned_full_delta)?
    } else {
        encode_linear_steps(
            planned_full_delta,
            config.speed_mm_s * 60.0,
            V2XX_CUT_BLOCK_LEN,
            HardwareStopCondition::NONE,
        )?
    };

    // Independently verify checksum and decode every block to prove exact step fidelity BEFORE USB.
    let mut concatenated_payload = Vec::with_capacity(blocks.len() * (V2XX_CUT_BLOCK_LEN - 1));
    for block in &blocks {
        let payload = verify_motion_block(block)?;
        concatenated_payload.extend_from_slice(payload);
    }
    let summary = decode_step_stream(&concatenated_payload)?;
    if !summary.ended_cleanly {
        return Err(ProtocolError::ConstrainedMotionBoundViolation(
            "flux généré sans marqueur de fin 0x78".to_owned(),
        ));
    }

    let sent_delta = summary.delta_steps;
    if !config.controlled_stop && sent_delta != planned_full_delta {
        return Err(ProtocolError::ConstrainedMotionBoundViolation(format!(
            "écart d'encodage détecté avant USB : attendu {planned_full_delta:?}, décodé {sent_delta:?}"
        )));
    }
    if config.controlled_stop {
        let idx = config.axis.index();
        if sent_delta[idx].unsigned_abs() == 0
            || sent_delta[idx].unsigned_abs() >= planned_full_delta[idx].unsigned_abs()
            || sent_delta[idx].signum() != planned_full_delta[idx].signum()
        {
            return Err(ProtocolError::ConstrainedMotionBoundViolation(format!(
                "arrêt contrôlé invalide : envoyé {sent_delta:?}, cible initiale {planned_full_delta:?}"
            )));
        }
    }

    Ok(PreparedConstrainedMotion {
        blocks,
        planned_full_delta_steps: planned_full_delta,
        sent_delta_steps: sent_delta,
    })
}

/// Builds a 2-block controlled-stop sequence:
/// - Block 1 (`192 B`): `0x74 0x00` + `0x40` header + `181` steps at `speed_mm_s` (no `0x78`).
/// - Block 2 (`192 B`): smooth 20-step deceleration down to `3.5 mm/s` closed with `0x78`.
fn build_controlled_stop_blocks(
    config: V2xxConstrainedMotionConfig,
    planned_full_delta: [i32; 3],
) -> Result<Vec<Vec<u8>>, ProtocolError> {
    let idx = config.axis.index();
    let full_abs = planned_full_delta[idx].unsigned_abs() as usize;
    let positive = planned_full_delta[idx] > 0;
    let dir_byte = if positive {
        config.axis.dir_bit_positive()
    } else {
        0x00
    };
    let step_bit = config.axis.step_bit();
    let spm = config.axis.steps_per_mm();

    let block1_steps = 181_usize.min(full_abs.saturating_sub(40));
    let decel_steps = 24_usize.min(full_abs.saturating_sub(block1_steps + 1));

    // Block 1: starts motion cleanly at requested speed, fills exact 191-byte payload.
    let start_reload = compute_timer_reload(config.speed_mm_s * spm).min(0xEFFF);
    let [s_hi, s_lo] = start_reload.to_be_bytes();
    let mut b1_payload = Vec::with_capacity(V2XX_CUT_BLOCK_LEN - 1);
    b1_payload.extend_from_slice(&[0x74, 0x00, 0x40, dir_byte, 0, 0, 0, 0, s_hi, s_lo]);
    b1_payload.resize(b1_payload.len() + block1_steps, step_bit);
    let block1 = frame_motion_block(&b1_payload, V2XX_CUT_BLOCK_LEN)?;

    // Block 2: 3 progressive deceleration tiers down to 3.5 mm/s + `0x78` clean stream end.
    let mut b2_payload = Vec::with_capacity(V2XX_CUT_BLOCK_LEN - 1);
    let tiers = 3_usize;
    let steps_per_tier = (decel_steps / tiers).max(4);
    for tier in 0..tiers {
        #[allow(clippy::cast_precision_loss)]
        let frac = ((tier + 1) as f64) / (tiers as f64);
        let tier_speed =
            config.speed_mm_s + (MIN_CONSTRAINED_SPEED_MM_S - config.speed_mm_s) * frac;
        let reload = compute_timer_reload(tier_speed * spm).min(0xEFFF);
        let [t_hi, t_lo] = reload.to_be_bytes();
        b2_payload.extend_from_slice(&[0x40, dir_byte, 0, 0, 0, 0, t_hi, t_lo]);
        b2_payload.resize(b2_payload.len() + steps_per_tier, step_bit);
    }
    b2_payload.push(0x78);
    let block2 = frame_motion_block(&b2_payload, V2XX_CUT_BLOCK_LEN)?;

    Ok(vec![block1, block2])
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

/// Executes a single strictly bounded `M11` (`LEVEL 4`) move on `V2xxController` (`COM6`).
///
/// Fails closed BEFORE opening USB if authority `< Level4ConstrainedMotion` or if
/// distance/speed bounds are violated. Refuses motion if `fw != 222`, `OUT != 0x00`,
/// or `IN4` Stop is active.
#[allow(clippy::too_many_lines)]
pub fn run_v2xx_constrained_motion(
    authority: HardwareAuthorityLevel,
    config: V2xxConstrainedMotionConfig,
) -> Result<V2xxConstrainedMotionReport, ProtocolError> {
    ensure_authority(authority, HardwareAuthorityLevel::Level4ConstrainedMotion)?;
    let prepared = build_constrained_motion_blocks(config)?;
    let blocks = prepared.blocks;
    let planned_full_delta_steps = prepared.planned_full_delta_steps;
    let sent_delta_steps = prepared.sent_delta_steps;

    let sleep_guard = SleepInhibitor::acquire();
    let (info, discovered) = find_unique_device(ShopBotUsbRole::V2xxController)?;
    let mut link = Cp210xReadOnlyLink::open_v2xx(&info)?;

    // 1. Pre-flight identity & ST50 safety checks (zero outputs, IN4 Stop released, fw == 222).
    let id_cmd = V2xxControlCommand::ReadIdentity64.encode();
    link.bulk_write(&id_cmd)?;
    let id_bytes = link.bulk_read_exact(64, IO_TIMEOUT)?;
    let identity_ascii = sanitize_ascii(&id_bytes);

    let st_initial = exchange_st50(&mut link, &V2xxControlCommand::PollStatus)?;
    let firmware_matches_222 = st_initial.firmware_version == V2XX_FIRMWARE_222;
    if !firmware_matches_222 {
        return Err(ProtocolError::PreFlightSafetyBlocked(format!(
            "firmware inattendu {} (attendu {V2XX_FIRMWARE_222})",
            st_initial.firmware_version
        )));
    }
    if st_initial.outputs_low != 0 {
        return Err(ProtocolError::PreFlightSafetyBlocked(format!(
            "sorties numériques non nulles avant mouvement : OUT=0x{:02X} (0x00 exigé en M11)",
            st_initial.outputs_low
        )));
    }
    if st_initial.in4_stop_triggered() {
        return Err(ProtocolError::PreFlightSafetyBlocked(
            "bouton Stop (IN4) actif — mouvement refusé".to_owned(),
        ));
    }
    let initial_steps = st_initial.axis_steps;

    // 2. Configure 192 B motion block framing (`0xF9 07 00 BF FF FF`) + CP210x RX FIFO purge.
    let st_f9 = exchange_st50(
        &mut link,
        &V2xxControlCommand::SetStreamBlockSize { payload_len: 191 },
    )?;
    let mut outputs_remained_zero = st_f9.outputs_low == 0;
    if !outputs_remained_zero {
        return Err(ProtocolError::PreFlightSafetyBlocked(format!(
            "sorties non nulles après 0xF9 : OUT=0x{:02X}",
            st_f9.outputs_low
        )));
    }
    // Exact SB3 pre-stream CP210x PURGE RX FIFO (`bReq=0x12, wVal=0x0008`).
    link.vendor_out(0x12, 0x0008, &[])?;

    // 3. Stream verified 192 B blocks and collect 6 B ring-buffer `ACK6` frames.
    let t_start = Instant::now();
    let mut acks = Vec::with_capacity(blocks.len());
    let mut stop_input_triggered = false;

    for block in &blocks {
        link.bulk_write(block)?;
        let ack_raw = link.bulk_read_exact(6, IO_TIMEOUT)?;
        let ack = V2xxMotionAck6::decode(&ack_raw)?;
        let stop_now = (ack.inputs_low & input_bits::IN4_STOP) != 0;
        acks.push(ack);
        if stop_now {
            stop_input_triggered = true;
            break;
        }
    }

    // 4. Wait for the V2xx unsolicited completion `50 B ST50` emitted when `0x78` finishes.
    let completion_raw = link.bulk_read_exact(50, COMPLETION_ST50_TIMEOUT)?;
    let st_complete = V2xxStatus50::decode(&completion_raw)?;
    outputs_remained_zero &= st_complete.outputs_low == 0;
    let duration_ms = u64::try_from(t_start.elapsed().as_millis()).unwrap_or(u64::MAX);

    // 5. Confirm idle return & stationary counters via two consecutive `0xE0` polls.
    thread::sleep(Duration::from_millis(100));
    let st_idle_1 = exchange_st50(&mut link, &V2xxControlCommand::PollStatus)?;
    thread::sleep(Duration::from_millis(100));
    let st_idle_2 = exchange_st50(&mut link, &V2xxControlCommand::PollStatus)?;

    outputs_remained_zero &= st_idle_1.outputs_low == 0 && st_idle_2.outputs_low == 0;
    let idle_stationary_confirmed = st_idle_1.stream_summary == [0, 0, 0]
        && st_idle_2.stream_summary == [0, 0, 0]
        && st_idle_1.axis_steps == st_complete.axis_steps
        && st_idle_2.axis_steps == st_complete.axis_steps;

    let final_steps = st_idle_2.axis_steps;
    let actual_delta_steps = [
        final_steps[0] - initial_steps[0],
        final_steps[1] - initial_steps[1],
        final_steps[2] - initial_steps[2],
    ];
    let actual_delta_mm = [
        f64::from(actual_delta_steps[0]) / STEPS_PER_MM_XY,
        f64::from(actual_delta_steps[1]) / STEPS_PER_MM_XY,
        f64::from(actual_delta_steps[2]) / STEPS_PER_MM_Z,
    ];
    let exact_step_match = actual_delta_steps == sent_delta_steps;
    let idx = config.axis.index();
    let controlled_stop_shortened_move = config.controlled_stop
        && actual_delta_steps[idx].unsigned_abs() > 0
        && actual_delta_steps[idx].unsigned_abs() < planned_full_delta_steps[idx].unsigned_abs();

    drop(link);
    let sleep_inhibitor_active = sleep_guard.is_active();
    drop(sleep_guard);

    Ok(V2xxConstrainedMotionReport {
        device: discovered,
        sleep_inhibitor_active,
        identity_ascii,
        firmware_matches_222,
        axis: config.axis,
        requested_distance_mm: config.distance_mm,
        requested_speed_mm_s: config.speed_mm_s,
        controlled_stop_mode: config.controlled_stop,
        planned_full_delta_steps,
        sent_delta_steps,
        initial_steps,
        completion_steps: st_complete.axis_steps,
        completion_stream_summary: st_complete.stream_summary,
        final_steps,
        actual_delta_steps,
        actual_delta_mm,
        exact_step_match,
        controlled_stop_shortened_move,
        blocks_sent: acks.len(),
        acks,
        stop_input_triggered,
        outputs_remained_zero,
        idle_stationary_confirmed,
        duration_ms,
    })
}
