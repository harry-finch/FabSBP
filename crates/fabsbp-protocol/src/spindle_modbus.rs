//! Typed Modbus RTU codec for `SpindleControl` (`COM7`, CP210x `VID_10C4 / PID_83C4`,
//! `9 600 bps 8N1`, slave address `0x01`, `CONFIRMED` in M2 capture `08-spindle.pcapng`).

use crate::ProtocolError;
use serde::{Deserialize, Serialize};

/// Observed `SpindleControl` UART baud rate (`SET_BAUDDIV = 0x0180` -> `9 600 bps`, `CONFIRMED`).
pub const SPINDLE_BAUD_RATE: u32 = 9_600;
/// Observed Modbus RTU slave address (`CONFIRMED`).
pub const SPINDLE_MODBUS_SLAVE: u8 = 0x01;
/// Holding register read via FC `0x03` to inspect active RPM setpoint (`CONFIRMED`).
pub const SPINDLE_REG_READ_RPM: u16 = 0x0023;
/// Holding register written via FC `0x10` to set target RPM (`CONFIRMED`).
pub const SPINDLE_REG_WRITE_RPM: u16 = 0x0280;

/// Candidate read-only holding registers (`FC 0x03`) to scan during `M15` Phase 0 (`LEVEL 2`)
/// to empirically identify `RUN` status, actual output frequency/RPM, output current/load,
/// and VFD fault codes (`HYPOTHESIS` / `UNKNOWN` until observed on the workshop VFD).
pub const CANDIDATE_VFD_MONITOR_REGISTERS: &[u16] = &[
    // Neighborhood around the CONFIRMED 0x0023 register on this ShopBot SpindleControl VFD.
    0x0020, 0x0021, 0x0022, 0x0023, 0x0024, 0x0025, 0x0026, 0x0027, 0x0028, 0x0029, 0x002A, 0x002B,
    0x002C, 0x002D, 0x002E, 0x002F,
    // Standard Delta VFD-B/M/E monitoring block (error, status, cmd freq, out freq, out current, DC bus).
    0x2100, 0x2101, 0x2102, 0x2103, 0x2104, 0x2105, 0x2106, 0x2107,
];

/// Decoded result of a strictly read-only Modbus `FC 0x03` single-register query.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", content = "value", rename_all = "snake_case")]
pub enum ModbusReadOutcome {
    /// Register returned a valid 16-bit big-endian value with verified CRC-16.
    Value(u16),
    /// VFD returned a valid Modbus exception frame (`0x83`, e.g. `0x02` = illegal data address).
    Exception(u8),
}

/// Measured spindle VFD telemetry (`M15` / `R-019`), strictly distinct from programmed setpoints.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct SpindleVfdTelemetry {
    /// Confirmed setpoint read back from `0x0023` (`CONFIRMED` register).
    pub setpoint_rpm_readback: Option<u16>,
    /// Measured output speed (`RPM`) when the VFD exposes an output frequency/RPM register.
    pub actual_rpm_measured: Option<u16>,
    /// Measured motor output current (`A`) when the VFD exposes an output current register.
    pub output_current_amps: Option<f64>,
    /// Measured motor load (`%`) when exposed or derived from rated current.
    pub motor_load_pct: Option<f64>,
    /// VFD alarm / fault code (`0` or `None` = no active fault).
    pub vfd_fault_code: Option<u16>,
}

/// Decision produced by the pre-cut spindle start guard (`M15` / `R-019`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SpindleStartGuardDecision {
    /// Setpoint readback confirmed (and actual speed confirmed non-zero when sensor available).
    AllowMotion,
    /// Motion MUST remain blocked (e.g. `COM7` missing, RPM mismatch, VFD fault, or spindle key `OFF` / `0 Hz`).
    BlockMotion { reason: String },
}

/// Evaluates whether cutting motion may start after `C6` + warmup based strictly on `COM7` evidence.
///
/// - Refuses if `setpoint_rpm_readback` is missing, out of profile `[min_rpm, max_rpm]`, or diverges
///   from `requested_rpm` by more than `tolerance_rpm`.
/// - Refuses if `vfd_fault_code` reports any non-zero VFD fault.
/// - When `actual_rpm_measured` is supported by the VFD: refuses if the spindle stayed at `0 RPM`
///   (the classic signature of a spindle safety key left `OFF`!) or below `min_rpm / 2`.
#[must_use]
pub fn evaluate_spindle_start_guard(
    requested_rpm: u16,
    min_rpm: u16,
    max_rpm: u16,
    tolerance_rpm: u16,
    telemetry: &SpindleVfdTelemetry,
) -> SpindleStartGuardDecision {
    if requested_rpm < min_rpm || requested_rpm > max_rpm {
        return SpindleStartGuardDecision::BlockMotion {
            reason: format!(
                "consigne broche {requested_rpm} tr/min hors plage profil [{min_rpm}..={max_rpm}]"
            ),
        };
    }
    if let Some(code) = telemetry.vfd_fault_code {
        if code != 0 {
            return SpindleStartGuardDecision::BlockMotion {
                reason: format!("défaut variateur VFD actif (code 0x{code:04X})"),
            };
        }
    }
    let Some(readback) = telemetry.setpoint_rpm_readback else {
        return SpindleStartGuardDecision::BlockMotion {
            reason: "aucune confirmation Modbus COM7 (reg 0x0023) — démarrage broche refusé"
                .to_owned(),
        };
    };
    if readback.abs_diff(requested_rpm) > tolerance_rpm {
        return SpindleStartGuardDecision::BlockMotion {
            reason: format!(
                "consigne relue COM7 ({readback} tr/min) divergente de la consigne demandée ({requested_rpm} tr/min)"
            ),
        };
    }
    if let Some(actual) = telemetry.actual_rpm_measured {
        if actual == 0 {
            return SpindleStartGuardDecision::BlockMotion {
                reason: "broche immobile après C6 (0 tr/min mesuré) — vérifiez que la clé de sécurité broche est armée sur ON"
                    .to_owned(),
            };
        }
        let min_running = (min_rpm / 2).max(1);
        if actual < min_running {
            return SpindleStartGuardDecision::BlockMotion {
                reason: format!(
                    "vitesse réelle broche insuffisante ({actual} tr/min < seuil {min_running} tr/min)"
                ),
            };
        }
    }
    SpindleStartGuardDecision::AllowMotion
}

/// Computes standard CRC-16/MODBUS (polynomial `0xA001`, init `0xFFFF`).
pub fn crc16_modbus(bytes: &[u8]) -> u16 {
    let mut crc = 0xFFFF_u16;
    for &byte in bytes {
        crc ^= u16::from(byte);
        for _ in 0..8 {
            if (crc & 0x0001) != 0 {
                crc = (crc >> 1) ^ 0xA001;
            } else {
                crc >>= 1;
            }
        }
    }
    crc
}

/// Verifies trailing little-endian CRC-16/MODBUS on a frame.
pub fn verify_modbus_crc(frame: &[u8]) -> Result<(), ProtocolError> {
    if frame.len() < 4 {
        return Err(ProtocolError::InvalidFrameLength {
            context: "ModbusRTU",
            expected: 4,
            actual: frame.len(),
        });
    }
    let body = &frame[..frame.len() - 2];
    let expected = crc16_modbus(body);
    let actual = u16::from_le_bytes([frame[frame.len() - 2], frame[frame.len() - 1]]);
    if actual != expected {
        return Err(ProtocolError::ModbusCrcMismatch { expected, actual });
    }
    Ok(())
}

/// Encodes a strictly read-only `FC 0x03` Read Holding Register (`register`, qty `1`) -> 8-byte RTU frame.
pub fn encode_read_holding_register(slave: u8, register: u16) -> [u8; 8] {
    let [r_hi, r_lo] = register.to_be_bytes();
    let body = [slave, 0x03, r_hi, r_lo, 0x00, 0x01];
    let [c_lo, c_hi] = crc16_modbus(&body).to_le_bytes();
    [
        body[0], body[1], body[2], body[3], body[4], body[5], c_lo, c_hi,
    ]
}

/// Decodes either a 7-byte `FC 0x03` value frame OR a 5-byte `0x83` Modbus exception frame.
pub fn decode_read_holding_outcome(
    frame: &[u8],
    expected_slave: u8,
) -> Result<ModbusReadOutcome, ProtocolError> {
    verify_modbus_crc(frame)?;
    if frame[0] != expected_slave {
        return Err(ProtocolError::InvalidModbusResponse);
    }
    if frame.len() == 5 && frame[1] == 0x83 {
        return Ok(ModbusReadOutcome::Exception(frame[2]));
    }
    if frame.len() == 7 && frame[1] == 0x03 && frame[2] == 0x02 {
        return Ok(ModbusReadOutcome::Value(u16::from_be_bytes([
            frame[3], frame[4],
        ])));
    }
    Err(ProtocolError::InvalidModbusResponse)
}

/// Encodes `FC 0x03` Read Holding Register (`0x0023`, qty `1`) -> 8-byte RTU frame.
pub fn encode_read_rpm_request(slave: u8) -> [u8; 8] {
    encode_read_holding_register(slave, SPINDLE_REG_READ_RPM)
}

/// Decodes a 7-byte `FC 0x03` response and returns the reported RPM value.
pub fn decode_read_rpm_response(frame: &[u8], expected_slave: u8) -> Result<u16, ProtocolError> {
    if frame.len() != 7 {
        return Err(ProtocolError::InvalidFrameLength {
            context: "ModbusReadRpmResponse",
            expected: 7,
            actual: frame.len(),
        });
    }
    verify_modbus_crc(frame)?;
    if frame[0] != expected_slave || frame[1] != 0x03 || frame[2] != 0x02 {
        return Err(ProtocolError::InvalidModbusResponse);
    }
    Ok(u16::from_be_bytes([frame[3], frame[4]]))
}

/// Encodes `FC 0x10` Write Multiple Registers (`0x0280`, qty `1`, `rpm`) -> 11-byte RTU frame.
pub fn encode_write_rpm_request(slave: u8, rpm: u16) -> [u8; 11] {
    let [r_hi, r_lo] = SPINDLE_REG_WRITE_RPM.to_be_bytes();
    let [v_hi, v_lo] = rpm.to_be_bytes();
    let body = [slave, 0x10, r_hi, r_lo, 0x00, 0x01, 0x02, v_hi, v_lo];
    let [c_lo, c_hi] = crc16_modbus(&body).to_le_bytes();
    [
        body[0], body[1], body[2], body[3], body[4], body[5], body[6], body[7], body[8], c_lo, c_hi,
    ]
}

/// Verifies an 8-byte `FC 0x10` write acknowledgement frame.
pub fn decode_write_rpm_ack(frame: &[u8], expected_slave: u8) -> Result<(), ProtocolError> {
    if frame.len() != 8 {
        return Err(ProtocolError::InvalidFrameLength {
            context: "ModbusWriteRpmAck",
            expected: 8,
            actual: frame.len(),
        });
    }
    verify_modbus_crc(frame)?;
    let [r_hi, r_lo] = SPINDLE_REG_WRITE_RPM.to_be_bytes();
    if frame[0] != expected_slave
        || frame[1] != 0x10
        || frame[2] != r_hi
        || frame[3] != r_lo
        || frame[4] != 0x00
        || frame[5] != 0x01
    {
        return Err(ProtocolError::InvalidModbusResponse);
    }
    Ok(())
}
