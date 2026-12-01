//! Typed Modbus RTU codec for `SpindleControl` (`COM7`, CP210x `VID_10C4 / PID_83C4`,
//! `9 600 bps 8N1`, slave address `0x01`, `CONFIRMED` in M2 capture `08-spindle.pcapng`).

use crate::ProtocolError;

/// Observed `SpindleControl` UART baud rate (`SET_BAUDDIV = 0x0180` -> `9 600 bps`, `CONFIRMED`).
pub const SPINDLE_BAUD_RATE: u32 = 9_600;
/// Observed Modbus RTU slave address (`CONFIRMED`).
pub const SPINDLE_MODBUS_SLAVE: u8 = 0x01;
/// Holding register read via FC `0x03` to inspect active RPM setpoint (`CONFIRMED`).
pub const SPINDLE_REG_READ_RPM: u16 = 0x0023;
/// Holding register written via FC `0x10` to set target RPM (`CONFIRMED`).
pub const SPINDLE_REG_WRITE_RPM: u16 = 0x0280;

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

/// Encodes `FC 0x03` Read Holding Register (`0x0023`, qty `1`) -> 8-byte RTU frame.
pub fn encode_read_rpm_request(slave: u8) -> [u8; 8] {
    let [r_hi, r_lo] = SPINDLE_REG_READ_RPM.to_be_bytes();
    let body = [slave, 0x03, r_hi, r_lo, 0x00, 0x01];
    let [c_lo, c_hi] = crc16_modbus(&body).to_le_bytes();
    [
        body[0], body[1], body[2], body[3], body[4], body[5], c_lo, c_hi,
    ]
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
