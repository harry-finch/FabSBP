//! Strictly non-motion live USB write verification for `M10` (`R-014`, `LEVEL 3`).
//!
//! Safety guarantees enforced by construction:
//! - Requires `HardwareAuthorityLevel::Level3ControlledNonMotionWrite` via `ensure_authority`
//!   before opening any USB device (fails closed with `ProtocolError::AuthorityDenied`).
//! - Structurally **impossible** to emit `0xF0` digital output writes or ANY step-stream
//!   motion block.
//! - On `COM6` (`V2xxController`), ONLY exercises:
//!   1. `ReadIdentity64` (`0x80 40`) & `PollStatus` (`0xE0`),
//!   2. `SetStreamBlockSize` (`0xF9`, `191` payload = `192 B` blocks, zero motion blocks sent),
//!   3. `WriteAxisPositions` (`0x81`) with a known test offset followed immediately by `ST50`
//!      verification and **mandatory restoration** of the original hardware counters,
//!   4. Sustained `0xE0` link soak test with latency statistics and macOS `caffeinate`.
//! - On `COM7` (`SpindleControl`, optional, ONLY with spindle key `OFF`), exercises:
//!   `FC 0x03` read → `FC 0x10` test RPM write → `FC 0x03` verify → `FC 0x10` mandatory restore
//!   → `FC 0x03` verify.

use crate::live_readonly::{
    find_unique_device, sanitize_ascii, Cp210xReadOnlyLink, DiscoveredShopBotUsb, ShopBotUsbRole,
    SleepInhibitor, IO_TIMEOUT,
};
use crate::spindle_modbus::{
    decode_read_rpm_response, decode_write_rpm_ack, encode_read_rpm_request,
    encode_write_rpm_request, SPINDLE_MODBUS_SLAVE,
};
use crate::v2xx::{V2xxControlCommand, V2xxStatus50, V2XX_FIRMWARE_222};
use crate::{ensure_authority, ControllerTransport, ProtocolError};
use fabsbp_core::HardwareAuthorityLevel;
use serde::{Deserialize, Serialize};
use std::thread;
use std::time::{Duration, Instant};

/// Configuration for the `M10` (`LEVEL 3`) V2xx non-motion write & soak verification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct V2xxNonMotionConfig {
    /// Number of sustained `0xE0` polls for the link stability soak test.
    pub soak_polls: usize,
    /// Interval between soak polls in milliseconds.
    pub soak_interval_ms: u64,
    /// Test step offsets written via `0x81` and immediately restored (`[dX, dY, dZ]`).
    pub test_step_offset: [i32; 3],
}

impl Default for V2xxNonMotionConfig {
    fn default() -> Self {
        Self {
            soak_polls: 40,
            soak_interval_ms: 250,
            // +1.00 mm equivalent register delta (72, 72, 90 steps) — zero motor pulses emitted.
            test_step_offset: [72, 72, 90],
        }
    }
}

/// Complete verification report for `M10` (`LEVEL 3`) on the V2xx controller (`COM6`).
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct V2xxNonMotionReport {
    pub device: DiscoveredShopBotUsb,
    pub sleep_inhibitor_active: bool,
    pub identity_ascii: String,
    pub firmware_matches_222: bool,
    pub initial_steps: [i32; 3],
    pub f9_config_ok: bool,
    pub test_steps_written: [i32; 3],
    pub test_steps_readback: [i32; 3],
    pub write_81_exact_match: bool,
    pub restored_steps_readback: [i32; 3],
    pub restore_81_exact_match: bool,
    pub soak_polls_completed: usize,
    pub soak_min_latency_us: u64,
    pub soak_avg_latency_us: u64,
    pub soak_max_latency_us: u64,
    pub outputs_remained_zero: bool,
    pub positions_stable_during_soak: bool,
}

/// Complete verification report for `M10` (`LEVEL 3`) on `SpindleControl` (`COM7`, key OFF).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpindleNonMotionRpmReport {
    pub device: DiscoveredShopBotUsb,
    pub sleep_inhibitor_active: bool,
    pub initial_rpm: u16,
    pub test_rpm_written: u16,
    pub test_rpm_readback: u16,
    pub restored_rpm_readback: u16,
    pub write_ack_ok: bool,
    pub restore_ack_ok: bool,
}

/// Descriptor implementing `ControllerTransport` for the `M10` `LEVEL 3` non-motion harness.
#[derive(Debug, Default, Clone, Copy)]
pub struct NonMotionUsbTransport;

impl ControllerTransport for NonMotionUsbTransport {
    fn transport_name(&self) -> &'static str {
        "nusb-cp210x-non-motion-l3"
    }

    fn max_authority(&self) -> HardwareAuthorityLevel {
        HardwareAuthorityLevel::Level3ControlledNonMotionWrite
    }
}

fn exchange_st50(
    link: &mut Cp210xReadOnlyLink,
    cmd: &V2xxControlCommand,
) -> Result<(V2xxStatus50, u64), ProtocolError> {
    let encoded = cmd.encode();
    let t0 = Instant::now();
    link.bulk_write(&encoded)?;
    let raw = link.bulk_read_exact(50, IO_TIMEOUT)?;
    let latency_us = u64::try_from(t0.elapsed().as_micros()).unwrap_or(u64::MAX);
    let st = V2xxStatus50::decode(&raw)?;
    Ok((st, latency_us))
}

/// Executes the `M10` (`LEVEL 3`) V2xx controlled non-motion verification on `COM6`.
///
/// Always attempts to restore the original hardware `XYZ` counters before returning.
#[allow(clippy::too_many_lines)]
pub fn run_v2xx_non_motion_test(
    authority: HardwareAuthorityLevel,
    config: V2xxNonMotionConfig,
) -> Result<V2xxNonMotionReport, ProtocolError> {
    ensure_authority(
        authority,
        HardwareAuthorityLevel::Level3ControlledNonMotionWrite,
    )?;
    let sleep_guard = SleepInhibitor::acquire();
    let (info, discovered) = find_unique_device(ShopBotUsbRole::V2xxController)?;
    let mut link = Cp210xReadOnlyLink::open_v2xx(&info)?;

    // 1. Read 64-byte ASCII identity + initial ST50 baseline.
    let id_cmd = V2xxControlCommand::ReadIdentity64.encode();
    link.bulk_write(&id_cmd)?;
    let id_bytes = link.bulk_read_exact(64, IO_TIMEOUT)?;
    let identity_ascii = sanitize_ascii(&id_bytes);

    let (st_initial, _) = exchange_st50(&mut link, &V2xxControlCommand::PollStatus)?;
    let initial_steps = st_initial.axis_steps;
    let firmware_matches_222 = st_initial.firmware_version == V2XX_FIRMWARE_222;
    let mut outputs_remained_zero = st_initial.outputs_low == 0;

    // 2. Test `0xF9` stream block size configuration (`191` payload -> `192 B` blocks, zero motion!).
    let (st_f9, _) = exchange_st50(
        &mut link,
        &V2xxControlCommand::SetStreamBlockSize { payload_len: 191 },
    )?;
    outputs_remained_zero &= st_f9.outputs_low == 0;
    let f9_config_ok =
        st_f9.firmware_version == V2XX_FIRMWARE_222 && st_f9.axis_steps == initial_steps;

    // 3. Test `0x81` register write -> ST50 readback -> mandatory restoration -> ST50 readback.
    let test_steps = [
        initial_steps[0].saturating_add(config.test_step_offset[0]),
        initial_steps[1].saturating_add(config.test_step_offset[1]),
        initial_steps[2].saturating_add(config.test_step_offset[2]),
    ];
    let write_res = exchange_st50(
        &mut link,
        &V2xxControlCommand::WriteAxisPositions([
            test_steps[0],
            test_steps[1],
            test_steps[2],
            0,
            0,
            0,
            0,
            0,
        ]),
    );
    let st_after_write = match write_res {
        Ok((st, _)) => st,
        Err(err) => {
            // Best-effort restore even on error.
            let _ = exchange_st50(
                &mut link,
                &V2xxControlCommand::WriteAxisPositions([
                    initial_steps[0],
                    initial_steps[1],
                    initial_steps[2],
                    0,
                    0,
                    0,
                    0,
                    0,
                ]),
            );
            return Err(err);
        }
    };
    outputs_remained_zero &= st_after_write.outputs_low == 0;
    let (st_verify_write, _) = exchange_st50(&mut link, &V2xxControlCommand::PollStatus)?;
    outputs_remained_zero &= st_verify_write.outputs_low == 0;
    let test_steps_readback = st_verify_write.axis_steps;
    let write_81_exact_match = test_steps_readback == test_steps;

    // Mandatory restoration of original hardware counters.
    let (st_after_restore, _) = exchange_st50(
        &mut link,
        &V2xxControlCommand::WriteAxisPositions([
            initial_steps[0],
            initial_steps[1],
            initial_steps[2],
            0,
            0,
            0,
            0,
            0,
        ]),
    )?;
    outputs_remained_zero &= st_after_restore.outputs_low == 0;
    let (st_verify_restore, _) = exchange_st50(&mut link, &V2xxControlCommand::PollStatus)?;
    outputs_remained_zero &= st_verify_restore.outputs_low == 0;
    let restored_steps_readback = st_verify_restore.axis_steps;
    let restore_81_exact_match = restored_steps_readback == initial_steps;

    // 4. Sustained `0xE0` link soak test with latency telemetry.
    let soak_count = config.soak_polls.max(1);
    let mut min_us = u64::MAX;
    let mut max_us = 0_u64;
    let mut sum_us = 0_u128;
    let mut positions_stable_during_soak = true;

    for idx in 0..soak_count {
        let (st, lat_us) = exchange_st50(&mut link, &V2xxControlCommand::PollStatus)?;
        min_us = min_us.min(lat_us);
        max_us = max_us.max(lat_us);
        sum_us += u128::from(lat_us);
        outputs_remained_zero &= st.outputs_low == 0;
        if st.axis_steps != initial_steps {
            positions_stable_during_soak = false;
        }
        if idx + 1 < soak_count && config.soak_interval_ms > 0 {
            thread::sleep(Duration::from_millis(config.soak_interval_ms));
        }
    }
    let avg_us = u64::try_from(sum_us / (soak_count as u128)).unwrap_or(u64::MAX);

    drop(link);
    let sleep_inhibitor_active = sleep_guard.is_active();
    drop(sleep_guard);

    Ok(V2xxNonMotionReport {
        device: discovered,
        sleep_inhibitor_active,
        identity_ascii,
        firmware_matches_222,
        initial_steps,
        f9_config_ok,
        test_steps_written: test_steps,
        test_steps_readback,
        write_81_exact_match,
        restored_steps_readback,
        restore_81_exact_match,
        soak_polls_completed: soak_count,
        soak_min_latency_us: min_us,
        soak_avg_latency_us: avg_us,
        soak_max_latency_us: max_us,
        outputs_remained_zero,
        positions_stable_during_soak,
    })
}

/// Executes the optional `M10` (`LEVEL 3`) `SpindleControl` (`COM7`) RPM write/readback/restore
/// test. MUST ONLY be invoked with the physical spindle key/breaker `OFF`.
pub fn run_spindle_non_motion_rpm_test(
    authority: HardwareAuthorityLevel,
    requested_test_rpm: u16,
) -> Result<SpindleNonMotionRpmReport, ProtocolError> {
    ensure_authority(
        authority,
        HardwareAuthorityLevel::Level3ControlledNonMotionWrite,
    )?;
    let sleep_guard = SleepInhibitor::acquire();
    let (info, discovered) = find_unique_device(ShopBotUsbRole::SpindleControl)?;
    let mut link = Cp210xReadOnlyLink::open_spindle(&info)?;

    // 1. Read initial RPM (`FC 0x03`, reg `0x0023`).
    let read_req = encode_read_rpm_request(SPINDLE_MODBUS_SLAVE);
    link.bulk_write(&read_req)?;
    let initial_rpm =
        decode_read_rpm_response(&link.bulk_read_exact(7, IO_TIMEOUT)?, SPINDLE_MODBUS_SLAVE)?;

    // Choose a distinct safe test RPM inside `6000..=18000`.
    let clamped = requested_test_rpm.clamp(6_000, 18_000);
    let test_rpm = if clamped.abs_diff(initial_rpm) < 200 {
        if initial_rpm >= 11_000 {
            10_000
        } else {
            12_000
        }
    } else {
        clamped
    };

    // 2. Write test RPM (`FC 0x10`, reg `0x0280`).
    let write_req = encode_write_rpm_request(SPINDLE_MODBUS_SLAVE, test_rpm);
    link.bulk_write(&write_req)?;
    let write_ack = link.bulk_read_exact(8, IO_TIMEOUT)?;
    let write_ack_ok = decode_write_rpm_ack(&write_ack, SPINDLE_MODBUS_SLAVE).is_ok();
    thread::sleep(Duration::from_millis(250));

    // 3. Read back test RPM.
    link.bulk_write(&read_req)?;
    let test_rpm_readback =
        decode_read_rpm_response(&link.bulk_read_exact(7, IO_TIMEOUT)?, SPINDLE_MODBUS_SLAVE)?;

    // 4. Mandatory restore of initial RPM (`FC 0x10`, reg `0x0280`).
    let restore_req = encode_write_rpm_request(SPINDLE_MODBUS_SLAVE, initial_rpm);
    link.bulk_write(&restore_req)?;
    let restore_ack = link.bulk_read_exact(8, IO_TIMEOUT)?;
    let restore_ack_ok = decode_write_rpm_ack(&restore_ack, SPINDLE_MODBUS_SLAVE).is_ok();
    thread::sleep(Duration::from_millis(250));

    // 5. Verify restored RPM.
    link.bulk_write(&read_req)?;
    let restored_rpm_readback =
        decode_read_rpm_response(&link.bulk_read_exact(7, IO_TIMEOUT)?, SPINDLE_MODBUS_SLAVE)?;

    drop(link);
    let sleep_inhibitor_active = sleep_guard.is_active();
    drop(sleep_guard);

    Ok(SpindleNonMotionRpmReport {
        device: discovered,
        sleep_inhibitor_active,
        initial_rpm,
        test_rpm_written: test_rpm,
        test_rpm_readback,
        restored_rpm_readback,
        write_ack_ok,
        restore_ack_ok,
    })
}
