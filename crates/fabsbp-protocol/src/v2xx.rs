//! Typed wire codec for the ShopBot V2xx controller (`COM6`, firmware `222`,
//! CP210x `VID_10C4 / PID_83C4`, `921 600 bps 8N1`).
//!
//! Every frame format and bit assignment here is directly grounded in the
//! passive captures documented in `docs/protocol/V2XX_WIRE_FORMAT.md` (`M2`).

use crate::ProtocolError;
use serde::{Deserialize, Serialize};

/// ShopBot custom Silicon Labs CP210x USB Vendor ID (`CONFIRMED`, M1).
pub const SHOPBOT_USB_VID: u16 = 0x10C4;
/// ShopBot custom Silicon Labs CP210x USB Product ID (`CONFIRMED`, M1).
pub const SHOPBOT_USB_PID: u16 = 0x83C4;
/// Observed V2xx firmware version reported in `ST50[0]` (`0xDE` = 222, `CONFIRMED`, M2).
pub const V2XX_FIRMWARE_222: u8 = 0xDE;
/// Observed V2xx UART baud rate (`SET_BAUDDIV = 0x0004` -> `921 600 bps`, `CONFIRMED`, M2).
pub const V2XX_BAUD_RATE: u32 = 921_600;
/// Observed controller ring-buffer capacity in motion blocks (`CONFIRMED`, M2).
pub const V2XX_RING_BUFFER_SLOTS: u8 = 8;
/// Implied hardware step-timer crystal frequency (`8 × 921 600 Hz`, `STRONGLY_INFERRED`, M2).
pub const V2XX_TIMER_CLOCK_HZ: u32 = 7_372_800;

/// Bit masks for `ST50[1]` / `ACK6[2]` (`IN1`–`IN4`, `CONFIRMED` in M2 captures 02/05/07).
pub mod input_bits {
    /// `IN1` — Z touch-plate (`3.2 mm`, active low `0x10 -> 0x00` on contact).
    pub const IN1_Z_PLATE: u8 = 0x10;
    /// `IN2` — X proximity switch (NC, `0x00 -> 0x20` on trigger).
    pub const IN2_X_PROX: u8 = 0x20;
    /// `IN3` — Y proximity switch (NC, `0x00 -> 0x40` on trigger).
    pub const IN3_Y_PROX: u8 = 0x40;
    /// `IN4` — Stop / Pause input (`0x00 -> 0x80` on trigger).
    pub const IN4_STOP: u8 = 0x80;
}

/// Bit masks for `0xF0` / `ST50[49]` digital outputs (`CONFIRMED` in M2 capture 06).
pub mod output_bits {
    /// `OUT1` — Spindle 1 ON/OFF.
    pub const OUT1_SPINDLE: u8 = 0x01;
    /// `OUT4` — Auxiliary output activated alongside spindle (`SO,4,1`).
    pub const OUT4_AUX: u8 = 0x08;
}

/// Host-to-controller control commands observed on `COM6` (`BULK OUT ep 0x01`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum V2xxControlCommand {
    /// `e0 ff ff ff ff ff` — Status poll returning 50-byte `ST50`.
    PollStatus,
    /// `80 40 ff ff ff ff` — Read 64-byte ASCII controller identity / EEPROM.
    ReadIdentity64,
    /// `f0 <low> <high> ff ff ff` — Set digital outputs (`low` mirrored in `ST50[49]`).
    SetOutputs { low: u8, high: u8 },
    /// `f9 07 <hi> <lo> ff ff` — Configure motion stream payload length (total block = `payload_len + 1`).
    SetStreamBlockSize { payload_len: u16 },
    /// `81 ff ff ff ff ff` + `8 × i32 BE` (38 bytes) — Write hardware axis step counters.
    WriteAxisPositions([i32; 8]),
    /// Observed 6-byte session / housekeeping command whose exact firmware sub-semantics
    /// remain partially inferred (`0xE1`, `0x90`, `0xC0`, `0xC1`, `0xDC`, `0xFB`).
    Raw6([u8; 6]),
}

impl V2xxControlCommand {
    /// Encodes the command into its exact wire bytes (6 or 38 bytes).
    pub fn encode(&self) -> Vec<u8> {
        match self {
            Self::PollStatus => vec![0xE0, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF],
            Self::ReadIdentity64 => vec![0x80, 0x40, 0xFF, 0xFF, 0xFF, 0xFF],
            Self::SetOutputs { low, high } => vec![0xF0, *low, *high, 0xFF, 0xFF, 0xFF],
            Self::SetStreamBlockSize { payload_len } => {
                let [hi, lo] = payload_len.to_be_bytes();
                vec![0xF9, 0x07, hi, lo, 0xFF, 0xFF]
            }
            Self::WriteAxisPositions(axes) => {
                let mut out = Vec::with_capacity(38);
                out.extend_from_slice(&[0x81, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF]);
                for steps in axes {
                    out.extend_from_slice(&steps.to_be_bytes());
                }
                out
            }
            Self::Raw6(raw) => raw.to_vec(),
        }
    }

    /// Decodes a 6-byte or 38-byte control command from wire bytes.
    pub fn decode(bytes: &[u8]) -> Result<Self, ProtocolError> {
        if bytes.len() == 38 && bytes[0] == 0x81 {
            let mut axes = [0_i32; 8];
            for (idx, slot) in axes.iter_mut().enumerate() {
                let off = 6 + idx * 4;
                let arr: [u8; 4] = bytes[off..off + 4].try_into().map_err(|_| {
                    ProtocolError::InvalidFrameLength {
                        context: "0x81 WriteAxisPositions",
                        expected: 38,
                        actual: bytes.len(),
                    }
                })?;
                *slot = i32::from_be_bytes(arr);
            }
            return Ok(Self::WriteAxisPositions(axes));
        }

        if bytes.len() != 6 {
            return Err(ProtocolError::InvalidFrameLength {
                context: "V2xxControlCommand",
                expected: 6,
                actual: bytes.len(),
            });
        }

        let raw: [u8; 6] = bytes
            .try_into()
            .map_err(|_| ProtocolError::InvalidFrameLength {
                context: "V2xxControlCommand",
                expected: 6,
                actual: bytes.len(),
            })?;

        match raw[0] {
            0xE0 => Ok(Self::PollStatus),
            0x80 if raw[1] == 0x40 => Ok(Self::ReadIdentity64),
            0xF0 => Ok(Self::SetOutputs {
                low: raw[1],
                high: raw[2],
            }),
            0xF9 if raw[1] == 0x07 => Ok(Self::SetStreamBlockSize {
                payload_len: u16::from_be_bytes([raw[2], raw[3]]),
            }),
            0x80 | 0x90 | 0xC0 | 0xC1 | 0xDC | 0xE1 | 0xF9 | 0xFB => Ok(Self::Raw6(raw)),
            other => Err(ProtocolError::UnknownOpcode(other)),
        }
    }
}

/// 50-byte status frame (`ST50`) returned on `BULK IN ep 0x81`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct V2xxStatus50 {
    pub firmware_version: u8,
    pub inputs_low: u8,
    pub inputs_high: u8,
    pub stream_summary: [u8; 3],
    pub analog_raw: [u16; 2],
    /// Signed 32-bit hardware step counters for `(X, Y, Z)`.
    pub axis_steps: [i32; 3],
    /// Cumulative executed step counter (`mod 65536`) in bytes `44..46`.
    pub total_steps_mod65536: u16,
    /// Exact mirror of digital outputs `OUT1..OUT8` in byte `49`.
    pub outputs_low: u8,
    /// Exact 50-byte raw wire frame in uppercase hex when decoded from USB (`None` in pure simulation, `R-028`).
    #[serde(default)]
    pub raw_hex: Option<String>,
}

fn encode_hex_50(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    let mut out = String::with_capacity(bytes.len() * 3);
    for (idx, b) in bytes.iter().enumerate() {
        if idx > 0 {
            out.push(' ');
        }
        let _ = write!(out, "{b:02X}");
    }
    out
}

impl V2xxStatus50 {
    /// Decodes a 50-byte `ST50` frame strictly.
    pub fn decode(bytes: &[u8]) -> Result<Self, ProtocolError> {
        if bytes.len() != 50 {
            return Err(ProtocolError::InvalidFrameLength {
                context: "ST50",
                expected: 50,
                actual: bytes.len(),
            });
        }
        let x = i32::from_be_bytes([bytes[18], bytes[19], bytes[20], bytes[21]]);
        let y = i32::from_be_bytes([bytes[22], bytes[23], bytes[24], bytes[25]]);
        let z = i32::from_be_bytes([bytes[26], bytes[27], bytes[28], bytes[29]]);
        let analog_0 = u16::from_be_bytes([bytes[8], bytes[9]]);
        let analog_1 = u16::from_be_bytes([bytes[10], bytes[11]]);
        let total = u16::from_be_bytes([bytes[44], bytes[45]]);

        Ok(Self {
            firmware_version: bytes[0],
            inputs_low: bytes[1],
            inputs_high: bytes[2],
            stream_summary: [bytes[3], bytes[4], bytes[5]],
            analog_raw: [analog_0, analog_1],
            axis_steps: [x, y, z],
            total_steps_mod65536: total,
            outputs_low: bytes[49],
            raw_hex: Some(encode_hex_50(bytes)),
        })
    }

    /// Encodes the status into its canonical 50-byte wire representation.
    pub fn encode(&self) -> [u8; 50] {
        let mut out = [0_u8; 50];
        out[0] = self.firmware_version;
        out[1] = self.inputs_low;
        out[2] = self.inputs_high;
        out[3..6].copy_from_slice(&self.stream_summary);
        out[8..10].copy_from_slice(&self.analog_raw[0].to_be_bytes());
        out[10..12].copy_from_slice(&self.analog_raw[1].to_be_bytes());
        out[16] = 0xFF;
        out[17] = 0xFF;
        out[18..22].copy_from_slice(&self.axis_steps[0].to_be_bytes());
        out[22..26].copy_from_slice(&self.axis_steps[1].to_be_bytes());
        out[26..30].copy_from_slice(&self.axis_steps[2].to_be_bytes());
        out[44..46].copy_from_slice(&self.total_steps_mod65536.to_be_bytes());
        out[49] = self.outputs_low;
        out
    }

    pub const fn in1_z_plate_high(&self) -> bool {
        (self.inputs_low & input_bits::IN1_Z_PLATE) != 0
    }

    pub const fn in2_x_prox_triggered(&self) -> bool {
        (self.inputs_low & input_bits::IN2_X_PROX) != 0
    }

    pub const fn in3_y_prox_triggered(&self) -> bool {
        (self.inputs_low & input_bits::IN3_Y_PROX) != 0
    }

    pub const fn in4_stop_triggered(&self) -> bool {
        (self.inputs_low & input_bits::IN4_STOP) != 0
    }

    pub const fn out1_spindle_on(&self) -> bool {
        (self.outputs_low & output_bits::OUT1_SPINDLE) != 0
    }

    pub const fn out4_aux_on(&self) -> bool {
        (self.outputs_low & output_bits::OUT4_AUX) != 0
    }
}

/// 6-byte motion-stream ring-buffer acknowledgement (`ACK6`) returned on `BULK IN`.
///
/// Explicitly represents **controller buffer acceptance**, NOT physical execution completion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct V2xxMotionAck6 {
    /// Free slots remaining in the 8-slot hardware ring buffer (`0x07..=0x01`).
    pub free_slots: u8,
    /// Received block sequence counter (`mod 256`).
    pub block_seq: u8,
    /// Live copy of `ST50[1]` during motion (`IN1`–`IN4`).
    pub inputs_low: u8,
    /// Live copy of `ST50[2]` during motion.
    pub inputs_high: u8,
    /// Observed internal progress / consumption byte (`ack[4]`).
    pub progress_raw: u8,
}

impl V2xxMotionAck6 {
    pub fn decode(bytes: &[u8]) -> Result<Self, ProtocolError> {
        if bytes.len() != 6 {
            return Err(ProtocolError::InvalidFrameLength {
                context: "ACK6",
                expected: 6,
                actual: bytes.len(),
            });
        }
        Ok(Self {
            free_slots: bytes[0],
            block_seq: bytes[1],
            inputs_low: bytes[2],
            inputs_high: bytes[3],
            progress_raw: bytes[4],
        })
    }

    pub const fn encode(self) -> [u8; 6] {
        [
            self.free_slots,
            self.block_seq,
            self.inputs_low,
            self.inputs_high,
            self.progress_raw,
            0x00,
        ]
    }
}

/// Computes the observed V2xx motion-block checksum (`SUM(payload) mod 256`).
pub fn motion_block_checksum(payload: &[u8]) -> u8 {
    payload
        .iter()
        .fold(0_u8, |acc, &byte| acc.wrapping_add(byte))
}

/// Verifies a full motion block (`128`, `192`, or `1024` bytes) and returns its payload slice.
pub fn verify_motion_block(block: &[u8]) -> Result<&[u8], ProtocolError> {
    if block.len() < 2 {
        return Err(ProtocolError::InvalidFrameLength {
            context: "MotionBlock",
            expected: 128,
            actual: block.len(),
        });
    }
    let payload = &block[..block.len() - 1];
    let actual = block[block.len() - 1];
    let expected = motion_block_checksum(payload);
    if actual != expected {
        return Err(ProtocolError::ChecksumMismatch { expected, actual });
    }
    Ok(payload)
}

/// Packs a motion payload slice into a framed block with its trailing `SUM mod 256` checksum.
pub fn frame_motion_block(payload: &[u8], block_len: usize) -> Result<Vec<u8>, ProtocolError> {
    if block_len < 2 || payload.len() > block_len - 1 {
        return Err(ProtocolError::InvalidFrameLength {
            context: "frame_motion_block",
            expected: block_len.saturating_sub(1),
            actual: payload.len(),
        });
    }
    let mut block = vec![0_u8; block_len];
    block[..payload.len()].copy_from_slice(payload);
    let chk = motion_block_checksum(&block[..block_len - 1]);
    block[block_len - 1] = chk;
    Ok(block)
}

/// Hardware stop-on-input rule embedded in the 8-byte `0x40` stream command (`CONFIRMED`, M2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct HardwareStopCondition {
    pub expected_high: u8,
    pub expected_low: u8,
    pub mask_high: u8,
    pub mask_low: u8,
}

impl HardwareStopCondition {
    pub const NONE: Self = Self {
        expected_high: 0,
        expected_low: 0,
        mask_high: 0,
        mask_low: 0,
    };

    /// Returns `true` when the observed input bytes satisfy the hardware stop trigger.
    pub const fn is_triggered(self, inputs_low: u8, inputs_high: u8) -> bool {
        ((inputs_low ^ self.expected_low) & self.mask_low) != 0
            || ((inputs_high ^ self.expected_high) & self.mask_high) != 0
    }
}

/// Decoded summary of a concatenated V2xx step-bytecode stream (checksums stripped).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DecodedStepStream {
    /// Net signed steps `(X, Y, Z)` produced by this stream.
    pub delta_steps: [i32; 3],
    /// Number of step events (matches `ST50[44..46]` delta on single-axis & arc moves).
    pub total_step_events: u32,
    /// Last active 16-bit timer reload value (`0x8000..=0xFFFF`).
    pub last_timer_reload: Option<u16>,
    /// Distinct non-empty hardware stop-on-input rules seen in `0x40` commands.
    pub stop_conditions: Vec<HardwareStopCondition>,
    /// Whether the stream terminated explicitly with opcode `0x78`.
    pub ended_cleanly: bool,
}

/// Decodes a concatenated V2xx step-stream payload strictly (fails closed on unknown opcodes).
pub fn decode_step_stream(stream: &[u8]) -> Result<DecodedStepStream, ProtocolError> {
    let mut idx = 0_usize;
    let mut dirs = [1_i32; 3];
    let mut delta_steps = [0_i32; 3];
    let mut total_step_events = 0_u32;
    let mut last_timer_reload = None;
    let mut stop_conditions = Vec::new();
    let mut ended_cleanly = false;

    while idx < stream.len() {
        let byte = stream[idx];
        match byte {
            0x00 => {
                idx += 1;
            }
            0x74 => {
                if idx + 1 >= stream.len() {
                    return Err(ProtocolError::TruncatedStepStream { offset: idx });
                }
                idx += 2;
            }
            0x78 => {
                ended_cleanly = true;
                break;
            }
            0x40 => {
                if idx + 8 > stream.len() {
                    return Err(ProtocolError::TruncatedStepStream { offset: idx });
                }
                let dir_byte = stream[idx + 1];
                dirs = [
                    if (dir_byte & 0x01) != 0 { 1 } else { -1 },
                    if (dir_byte & 0x02) != 0 { 1 } else { -1 },
                    if (dir_byte & 0x04) != 0 { 1 } else { -1 },
                ];
                let cond = HardwareStopCondition {
                    expected_high: stream[idx + 2],
                    expected_low: stream[idx + 3],
                    mask_high: stream[idx + 4],
                    mask_low: stream[idx + 5],
                };
                if (cond.mask_low != 0 || cond.mask_high != 0) && !stop_conditions.contains(&cond) {
                    stop_conditions.push(cond);
                }
                last_timer_reload = Some(u16::from_be_bytes([stream[idx + 6], stream[idx + 7]]));
                idx += 8;
            }
            0x60..=0x6F => {
                if idx + 1 >= stream.len() {
                    return Err(ProtocolError::TruncatedStepStream { offset: idx });
                }
                // Short-form high-speed timer reload: maps 0x60..=0x6F -> 0xF0..=0xFF.
                let hi = byte | 0x90;
                let lo = stream[idx + 1];
                last_timer_reload = Some(u16::from_be_bytes([hi, lo]));
                idx += 2;
            }
            0x01..=0x3F => {
                let interpolated_biaxis = (byte & 0x01) != 0;
                if interpolated_biaxis && idx + 1 >= stream.len() {
                    return Err(ProtocolError::TruncatedStepStream { offset: idx });
                }
                if (byte & 0x02) != 0 {
                    delta_steps[0] += dirs[0];
                }
                if (byte & 0x04) != 0 {
                    delta_steps[1] += dirs[1];
                }
                if (byte & 0x08) != 0 {
                    delta_steps[2] += dirs[2];
                }
                // Observed in M2 capture 04 (CG arc): 0x03 (X+Y) and 0x05 (Y+X) step
                // both planar axes with a 1-byte sub-period phase offset.
                if interpolated_biaxis {
                    if (byte & 0x02) != 0 && (byte & 0x04) == 0 {
                        delta_steps[1] += dirs[1];
                    } else if (byte & 0x04) != 0 && (byte & 0x02) == 0 {
                        delta_steps[0] += dirs[0];
                    }
                }
                if (byte & 0x1E) != 0 {
                    total_step_events = total_step_events.saturating_add(1);
                }
                idx += if interpolated_biaxis { 2 } else { 1 };
            }
            other => {
                return Err(ProtocolError::UnknownStepOpcode {
                    offset: idx,
                    byte: other,
                })
            }
        }
    }

    Ok(DecodedStepStream {
        delta_steps,
        total_step_events,
        last_timer_reload,
        stop_conditions,
        ended_cleanly,
    })
}
