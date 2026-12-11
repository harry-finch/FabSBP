//! Deterministic offline fake ShopBot V2xx controller (`COM6`) and Modbus RTU
//! spindle simulator (`COM7`) for software verification and fault injection (`M3.2`).
//!
//! Strictly `LEVEL 0 — OFFLINE ONLY`: performs zero hardware I/O while reproducing
//! the exact wire semantics established in `M2` (`V2XX_WIRE_FORMAT.md`).

use crate::spindle_modbus::{
    crc16_modbus, verify_modbus_crc, SPINDLE_MODBUS_SLAVE, SPINDLE_REG_READ_RPM,
    SPINDLE_REG_WRITE_RPM,
};
use crate::v2xx::{
    decode_step_stream, input_bits, verify_motion_block, V2xxControlCommand, V2xxMotionAck6,
    V2xxStatus50, V2XX_FIRMWARE_222, V2XX_RING_BUFFER_SLOTS,
};
use crate::{ControllerTransport, ProtocolError};
use fabsbp_core::HardwareAuthorityLevel;
use serde::{Deserialize, Serialize};

/// Explicit controller driver lifecycle state (per `driver-state-model.md`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DriverLifecycleState {
    Disconnected,
    Connecting,
    ConnectedIdle,
    Streaming,
    Pausing,
    Paused,
    Aborting,
    Faulted,
}

/// Explicit acknowledgement / execution confirmation state for a submitted motion block.
///
/// Separates ring-buffer acceptance (`ACK6`) from physical execution (`ST50`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BlockDeliveryState {
    Submitted,
    ControllerBuffered {
        free_slots: u8,
        block_seq: u8,
    },
    ExecutionConfirmed {
        axis_steps: [i32; 3],
        total_steps_mod65536: u16,
    },
}

/// Deterministic faults injectable into `FakeV2xxController` for safety tests (`M3.2` / `M8`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InjectedFault {
    None,
    DisconnectOnNextTransfer,
    TriggerStopInputIn4,
    CorruptNextAckChecksum,
}

/// Transport abstraction decoupling V2xx wire framing from physical USB/serial backends.
pub trait V2xxByteTransport: ControllerTransport {
    fn exchange_control(&mut self, command: &[u8]) -> Result<Vec<u8>, ProtocolError>;
    fn send_motion_block(&mut self, block: &[u8]) -> Result<V2xxMotionAck6, ProtocolError>;
}

/// Deterministic offline simulator of the workshop ShopBot V2xx controller (`fw 222`).
#[derive(Debug, Clone)]
pub struct FakeV2xxController {
    pub lifecycle: DriverLifecycleState,
    pub identity_ascii: [u8; 64],
    pub expected_block_len: usize,
    pub inputs_low: u8,
    pub inputs_high: u8,
    pub outputs_low: u8,
    pub axis_steps: [i32; 3],
    pub total_steps_mod65536: u16,
    pub buffered_blocks: Vec<Vec<u8>>,
    pub received_block_seq: u8,
    pub last_stream_summary: [u8; 3],
    pub injected_fault: InjectedFault,
}

impl Default for FakeV2xxController {
    fn default() -> Self {
        let mut identity = [b' '; 64];
        let label = b"PRSS052016I2S\"(04414??? XXXXXX 0 212RBKMachines 3D";
        identity[..label.len()].copy_from_slice(label);
        Self {
            lifecycle: DriverLifecycleState::ConnectedIdle,
            identity_ascii: identity,
            expected_block_len: 192,
            inputs_low: 0x0F,
            inputs_high: 0x0F,
            outputs_low: 0x00,
            axis_steps: [0, 0, 0],
            total_steps_mod65536: 0,
            buffered_blocks: Vec::new(),
            received_block_seq: 0,
            last_stream_summary: [0, 0, 0],
            injected_fault: InjectedFault::None,
        }
    }
}

impl FakeV2xxController {
    /// Builds the current 50-byte `ST50` snapshot reflecting hardware counters and I/O.
    pub fn snapshot_status(&self) -> V2xxStatus50 {
        V2xxStatus50 {
            firmware_version: V2XX_FIRMWARE_222,
            inputs_low: self.inputs_low,
            inputs_high: self.inputs_high,
            stream_summary: self.last_stream_summary,
            analog_raw: [0x0819, 0x02F6],
            axis_steps: self.axis_steps,
            total_steps_mod65536: self.total_steps_mod65536,
            outputs_low: self.outputs_low,
            raw_hex: None,
        }
    }

    /// Simulates physical execution of all currently buffered motion blocks, honoring
    /// embedded `0x40` hardware stop-on-input rules (`IN1`/`IN2`/`IN3`).
    pub fn drain_motion_buffer(&mut self) -> Result<BlockDeliveryState, ProtocolError> {
        if self.buffered_blocks.is_empty() {
            return Ok(BlockDeliveryState::ExecutionConfirmed {
                axis_steps: self.axis_steps,
                total_steps_mod65536: self.total_steps_mod65536,
            });
        }
        let mut concat = Vec::new();
        for blk in self.buffered_blocks.drain(..) {
            concat.extend_from_slice(&blk);
        }
        let decoded = decode_step_stream(&concat)?;

        let stopped_by_input = decoded
            .stop_conditions
            .iter()
            .any(|cond| cond.is_triggered(self.inputs_low, self.inputs_high));

        if !stopped_by_input {
            for axis in 0..3 {
                self.axis_steps[axis] =
                    self.axis_steps[axis].saturating_add(decoded.delta_steps[axis]);
            }
            #[allow(clippy::cast_possible_truncation)]
            let delta_tot = (decoded.total_step_events & 0xFFFF) as u16;
            self.total_steps_mod65536 = self.total_steps_mod65536.wrapping_add(delta_tot);
        }

        self.last_stream_summary = [0x00, 0x00, self.received_block_seq];
        self.lifecycle = DriverLifecycleState::ConnectedIdle;
        Ok(BlockDeliveryState::ExecutionConfirmed {
            axis_steps: self.axis_steps,
            total_steps_mod65536: self.total_steps_mod65536,
        })
    }

    /// Sets or clears an input bit (`input_bits::IN1_Z_PLATE`, `IN2_X_PROX`, `IN3_Y_PROX`, `IN4_STOP`).
    pub fn set_input_bit(&mut self, bit_mask: u8, high: bool) {
        if high {
            self.inputs_low |= bit_mask;
        } else {
            self.inputs_low &= !bit_mask;
        }
    }

    fn apply_fault(&mut self) -> Result<(), ProtocolError> {
        match self.injected_fault {
            InjectedFault::None => Ok(()),
            InjectedFault::DisconnectOnNextTransfer => {
                self.injected_fault = InjectedFault::None;
                self.lifecycle = DriverLifecycleState::Disconnected;
                Err(ProtocolError::Disconnected)
            }
            InjectedFault::TriggerStopInputIn4 => {
                self.injected_fault = InjectedFault::None;
                self.inputs_low |= input_bits::IN4_STOP;
                self.lifecycle = DriverLifecycleState::Faulted;
                Ok(())
            }
            InjectedFault::CorruptNextAckChecksum => {
                self.injected_fault = InjectedFault::None;
                Err(ProtocolError::ChecksumMismatch {
                    expected: 0xAA,
                    actual: 0x55,
                })
            }
        }
    }
}

impl ControllerTransport for FakeV2xxController {
    fn transport_name(&self) -> &'static str {
        "fake-v2xx-fw222-offline"
    }

    fn max_authority(&self) -> HardwareAuthorityLevel {
        HardwareAuthorityLevel::Level0OfflineOnly
    }
}

impl V2xxByteTransport for FakeV2xxController {
    fn exchange_control(&mut self, command: &[u8]) -> Result<Vec<u8>, ProtocolError> {
        self.apply_fault()?;
        let cmd = V2xxControlCommand::decode(command)?;
        match cmd {
            V2xxControlCommand::ReadIdentity64 => Ok(self.identity_ascii.to_vec()),
            V2xxControlCommand::PollStatus => {
                let status = self.snapshot_status().encode().to_vec();
                self.last_stream_summary = [0, 0, 0];
                Ok(status)
            }
            V2xxControlCommand::SetOutputs { low, .. } => {
                self.outputs_low = low;
                Ok(self.snapshot_status().encode().to_vec())
            }
            V2xxControlCommand::SetStreamBlockSize { payload_len } => {
                self.expected_block_len = usize::from(payload_len) + 1;
                self.received_block_seq = 0;
                Ok(self.snapshot_status().encode().to_vec())
            }
            V2xxControlCommand::WriteAxisPositions(axes) => {
                self.axis_steps = [axes[0], axes[1], axes[2]];
                self.total_steps_mod65536 = 0;
                Ok(self.snapshot_status().encode().to_vec())
            }
            V2xxControlCommand::Raw6(raw) => {
                if raw[0] == 0xC0 {
                    self.received_block_seq = 0;
                }
                Ok(self.snapshot_status().encode().to_vec())
            }
        }
    }

    fn send_motion_block(&mut self, block: &[u8]) -> Result<V2xxMotionAck6, ProtocolError> {
        self.apply_fault()?;
        if block.len() != self.expected_block_len {
            return Err(ProtocolError::InvalidFrameLength {
                context: "FakeV2xx motion block",
                expected: self.expected_block_len,
                actual: block.len(),
            });
        }
        let payload = verify_motion_block(block)?;
        if self.buffered_blocks.len() >= usize::from(V2XX_RING_BUFFER_SLOTS) {
            return Err(ProtocolError::RingBufferFull);
        }
        self.buffered_blocks.push(payload.to_vec());
        self.received_block_seq = self.received_block_seq.wrapping_add(1);
        self.lifecycle = DriverLifecycleState::Streaming;

        #[allow(clippy::cast_possible_truncation)]
        let used = self.buffered_blocks.len() as u8;
        let free_slots = V2XX_RING_BUFFER_SLOTS.saturating_sub(used);

        Ok(V2xxMotionAck6 {
            free_slots,
            block_seq: self.received_block_seq,
            inputs_low: self.inputs_low,
            inputs_high: self.inputs_high,
            progress_raw: self.received_block_seq,
        })
    }
}

/// Deterministic offline simulator for `COM7` `SpindleControl` (Modbus RTU slave 1).
#[derive(Debug, Clone)]
pub struct FakeSpindleModbus {
    pub slave_addr: u8,
    pub rpm_setpoint: u16,
    /// Simulated optional monitoring registers (`reg_addr -> u16`) for `M15` offline verification.
    pub extra_holding_registers: std::collections::BTreeMap<u16, u16>,
    /// Simulates the hardware spindle key interlock (`true` = key armed ON, `false` = key OFF).
    pub spindle_key_armed: bool,
    /// Simulated motor output current (`A`) when running.
    pub running_current_amps: f64,
    /// Simulated active VFD fault code (`0` = healthy).
    pub fault_code: u16,
}

impl Default for FakeSpindleModbus {
    fn default() -> Self {
        Self {
            slave_addr: SPINDLE_MODBUS_SLAVE,
            rpm_setpoint: 12_000,
            extra_holding_registers: std::collections::BTreeMap::new(),
            spindle_key_armed: true,
            running_current_amps: 2.4,
            fault_code: 0,
        }
    }
}

impl FakeSpindleModbus {
    /// Synthesizes measured VFD telemetry for offline `M15` start-guard verification.
    #[must_use]
    pub fn sample_telemetry(
        &self,
        out1_commanded: bool,
    ) -> crate::spindle_modbus::SpindleVfdTelemetry {
        let actually_spinning = out1_commanded && self.spindle_key_armed && self.fault_code == 0;
        let actual_rpm = if actually_spinning {
            self.rpm_setpoint
        } else {
            0
        };
        let current = if actually_spinning {
            self.running_current_amps
        } else {
            0.0
        };
        crate::spindle_modbus::SpindleVfdTelemetry {
            setpoint_rpm_readback: Some(self.rpm_setpoint),
            actual_rpm_measured: Some(actual_rpm),
            output_current_amps: Some(current),
            motor_load_pct: Some((current / 8.0 * 100.0).min(100.0)),
            vfd_fault_code: Some(self.fault_code),
        }
    }

    /// Processes a Modbus RTU request (`FC 0x03` holding reads or `FC 0x10` reg `0x0280`).
    pub fn exchange(&mut self, req: &[u8]) -> Result<Vec<u8>, ProtocolError> {
        verify_modbus_crc(req)?;
        if req[0] != self.slave_addr {
            return Err(ProtocolError::InvalidModbusResponse);
        }
        match req[1] {
            0x03 if req.len() == 8 => {
                let register_addr = u16::from_be_bytes([req[2], req[3]]);
                let value = if register_addr == SPINDLE_REG_READ_RPM {
                    self.rpm_setpoint
                } else if let Some(&v) = self.extra_holding_registers.get(&register_addr) {
                    v
                } else {
                    // Standard Modbus exception 0x02 (Illegal Data Address).
                    let body = [self.slave_addr, 0x83, 0x02];
                    let [c_lo, c_hi] = crc16_modbus(&body).to_le_bytes();
                    return Ok(vec![body[0], body[1], body[2], c_lo, c_hi]);
                };
                let [hi, lo] = value.to_be_bytes();
                let body = [self.slave_addr, 0x03, 0x02, hi, lo];
                let [c_lo, c_hi] = crc16_modbus(&body).to_le_bytes();
                Ok(vec![
                    body[0], body[1], body[2], body[3], body[4], c_lo, c_hi,
                ])
            }
            0x10 if req.len() == 11 => {
                let register_addr = u16::from_be_bytes([req[2], req[3]]);
                if register_addr != SPINDLE_REG_WRITE_RPM {
                    return Err(ProtocolError::InvalidModbusResponse);
                }
                self.rpm_setpoint = u16::from_be_bytes([req[7], req[8]]);
                let [r_hi, r_lo] = SPINDLE_REG_WRITE_RPM.to_be_bytes();
                let body = [self.slave_addr, 0x10, r_hi, r_lo, 0x00, 0x01];
                let [c_lo, c_hi] = crc16_modbus(&body).to_le_bytes();
                Ok(vec![
                    body[0], body[1], body[2], body[3], body[4], body[5], c_lo, c_hi,
                ])
            }
            _ => Err(ProtocolError::InvalidModbusResponse),
        }
    }
}
