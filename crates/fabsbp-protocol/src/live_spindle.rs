//! Supervised `LEVEL 7 — SPINDLE & OUTPUTS` Modbus RTU driver for `SpindleControl` (`COM7`, `M15` / `R-019`).
//!
//! Safety guarantees enforced by construction:
//! - Any RPM write requires `HardwareAuthorityLevel::Level7SpindleOutputControl` via `ensure_authority`
//!   BEFORE opening any USB device.
//! - Target RPM is strictly bounded against the machine profile's `[min_rpm, max_rpm]`.
//! - Every `FC 0x10` write (`0x0280`) is immediately verified by ACK decode AND `FC 0x03` readback
//!   (`0x0023`); any missing response or readback mismatch fails closed and prevents `OUT1` activation.

use crate::live_readonly::{find_unique_device, Cp210xReadOnlyLink, ShopBotUsbRole, IO_TIMEOUT};
use crate::spindle_modbus::{
    decode_read_rpm_response, decode_write_rpm_ack, encode_read_rpm_request,
    encode_write_rpm_request, evaluate_spindle_start_guard, SpindleStartGuardDecision,
    SpindleVfdTelemetry, SPINDLE_MODBUS_SLAVE,
};
use crate::{ensure_authority, ProtocolError};
use fabsbp_core::HardwareAuthorityLevel;
use std::thread;
use std::time::Duration;

/// Abstract `COM7` Modbus RTU spindle RPM port enabling end-to-end worker tests without USB.
pub trait SpindleRpmPort: Send {
    fn set_and_verify_rpm(
        &mut self,
        authority: HardwareAuthorityLevel,
        target_rpm: u16,
        min_rpm: u16,
        max_rpm: u16,
    ) -> Result<u16, ProtocolError>;

    fn read_and_verify_rpm(
        &mut self,
        authority: HardwareAuthorityLevel,
        min_rpm: u16,
        max_rpm: u16,
    ) -> Result<u16, ProtocolError>;
}

/// Real `nusb` CP210x `COM7` `SpindleControl` Modbus RTU implementation (`M15` / `LEVEL 7`).
#[derive(Debug, Default, Clone, Copy)]
pub struct LiveUsbSpindlePort;

impl SpindleRpmPort for LiveUsbSpindlePort {
    fn set_and_verify_rpm(
        &mut self,
        authority: HardwareAuthorityLevel,
        target_rpm: u16,
        min_rpm: u16,
        max_rpm: u16,
    ) -> Result<u16, ProtocolError> {
        set_and_verify_spindle_rpm(authority, target_rpm, min_rpm, max_rpm)
    }

    fn read_and_verify_rpm(
        &mut self,
        authority: HardwareAuthorityLevel,
        min_rpm: u16,
        max_rpm: u16,
    ) -> Result<u16, ProtocolError> {
        read_and_verify_spindle_rpm(authority, min_rpm, max_rpm)
    }
}

/// Runs [`evaluate_spindle_start_guard`] against the verified `COM7` setpoint telemetry (`AUD-007`).
///
/// Until `M15` Phase 0 qualifies the VFD `RUN` / actual-RPM / fault registers, `actual_rpm_measured`
/// and `fault_code` remain honestly `None` (never fabricated), and the guard enforces setpoint
/// bounds and readback integrity; once monitoring registers are populated, it also blocks on 0 RPM
/// (key OFF) or active VFD fault.
pub fn verify_spindle_start_guard_from_readback(
    confirmed_rpm: u16,
    min_rpm: u16,
    max_rpm: u16,
    actual_rpm_measured: Option<u16>,
    fault_code: Option<u16>,
) -> Result<u16, ProtocolError> {
    let telemetry = SpindleVfdTelemetry {
        setpoint_rpm_readback: Some(confirmed_rpm),
        actual_rpm_measured,
        output_current_amps: None,
        motor_load_pct: None,
        vfd_fault_code: fault_code,
    };
    match evaluate_spindle_start_guard(confirmed_rpm, min_rpm, max_rpm, 200, &telemetry) {
        SpindleStartGuardDecision::AllowMotion => Ok(confirmed_rpm),
        SpindleStartGuardDecision::BlockMotion { reason } => {
            Err(ProtocolError::PreFlightSafetyBlocked(reason))
        }
    }
}

/// Writes `target_rpm` to `SpindleControl` (`COM7`, reg `0x0280`) and reads back reg `0x0023`
/// to confirm exact agreement before allowing `OUT1` spindle activation (`M15` / `R-019`).
///
/// Fails closed if:
/// - `authority < Level7SpindleOutputControl`,
/// - `target_rpm` is outside `[min_rpm, max_rpm]`,
/// - `SpindleControl` USB (`COM7`) is absent or unresponsive,
/// - readback RPM diverges from `target_rpm`.
pub fn set_and_verify_spindle_rpm(
    authority: HardwareAuthorityLevel,
    target_rpm: u16,
    min_rpm: u16,
    max_rpm: u16,
) -> Result<u16, ProtocolError> {
    ensure_authority(
        authority,
        HardwareAuthorityLevel::Level7SpindleOutputControl,
    )?;
    if target_rpm < min_rpm || target_rpm > max_rpm {
        return Err(ProtocolError::PreFlightSafetyBlocked(format!(
            "consigne broche {target_rpm} tr/min hors plage sûre du profil [{min_rpm}..={max_rpm}]"
        )));
    }

    let (info, _discovered) = find_unique_device(ShopBotUsbRole::SpindleControl)?;
    let mut link = Cp210xReadOnlyLink::open_spindle(&info)?;

    let write_req = encode_write_rpm_request(SPINDLE_MODBUS_SLAVE, target_rpm);
    link.bulk_write(&write_req)?;
    let write_ack = link.bulk_read_exact(8, IO_TIMEOUT)?;
    decode_write_rpm_ack(&write_ack, SPINDLE_MODBUS_SLAVE)?;

    thread::sleep(Duration::from_millis(60));

    let read_req = encode_read_rpm_request(SPINDLE_MODBUS_SLAVE);
    link.bulk_write(&read_req)?;
    let read_resp = link.bulk_read_exact(7, IO_TIMEOUT)?;
    let confirmed_rpm = decode_read_rpm_response(&read_resp, SPINDLE_MODBUS_SLAVE)?;

    if confirmed_rpm != target_rpm {
        return Err(ProtocolError::PreFlightSafetyBlocked(format!(
            "relecture Modbus COM7 divergente : demandé {target_rpm} tr/min, relu {confirmed_rpm} tr/min"
        )));
    }
    verify_spindle_start_guard_from_readback(confirmed_rpm, min_rpm, max_rpm, None, None)
}

/// Reads the current RPM setpoint (`FC 0x03`, reg `0x0023`) from `SpindleControl` (`COM7`)
/// and verifies it lies within `[min_rpm, max_rpm]`.
pub fn read_and_verify_spindle_rpm(
    authority: HardwareAuthorityLevel,
    min_rpm: u16,
    max_rpm: u16,
) -> Result<u16, ProtocolError> {
    ensure_authority(authority, HardwareAuthorityLevel::Level2ReadOnlyLive)?;
    let (info, _discovered) = find_unique_device(ShopBotUsbRole::SpindleControl)?;
    let mut link = Cp210xReadOnlyLink::open_spindle(&info)?;

    let read_req = encode_read_rpm_request(SPINDLE_MODBUS_SLAVE);
    link.bulk_write(&read_req)?;
    let read_resp = link.bulk_read_exact(7, IO_TIMEOUT)?;
    let confirmed_rpm = decode_read_rpm_response(&read_resp, SPINDLE_MODBUS_SLAVE)?;

    verify_spindle_start_guard_from_readback(confirmed_rpm, min_rpm, max_rpm, None, None)
}
