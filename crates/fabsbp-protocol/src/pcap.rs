//! Pure-Rust offline `USBPcap` (`.pcap` / `.pcapng`, `LINKTYPE_USBPCAP = 249`)
//! capture reader and deterministic V2xx + `SpindleControl` replay verifier (`M3.2`).

use crate::spindle_modbus::{decode_read_rpm_response, decode_write_rpm_ack, verify_modbus_crc};
use crate::v2xx::{
    decode_step_stream, verify_motion_block, V2xxControlCommand, V2xxMotionAck6, V2xxStatus50,
};
use crate::ProtocolError;
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Standard `LINKTYPE_USBPCAP` link-layer header type.
pub const LINKTYPE_USBPCAP: u32 = 249;
/// USBPcap bulk transfer type constant.
pub const USBPCAP_TRANSFER_BULK: u8 = 3;

/// Single parsed `USBPcap` packet extracted from an offline capture file.
#[derive(Debug, Clone, PartialEq)]
pub struct UsbPcapPacket {
    pub timestamp_s: f64,
    pub bus: u16,
    pub device: u16,
    pub endpoint: u8,
    pub transfer_type: u8,
    pub payload: Vec<u8>,
}

impl UsbPcapPacket {
    pub const fn is_in(&self) -> bool {
        (self.endpoint & 0x80) != 0
    }
}

/// Summary produced by replaying an offline `USBPcap` capture through the V2xx & Modbus codecs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CaptureReplayReport {
    pub total_usb_packets: usize,
    pub duration_s: f64,
    pub v2xx_control_commands: usize,
    pub v2xx_status50_frames: usize,
    pub v2xx_identity_frames: usize,
    pub v2xx_motion_blocks_verified: usize,
    pub v2xx_motion_acks: usize,
    pub v2xx_motion_runs_decoded: usize,
    pub v2xx_last_xyz_steps: Option<[i32; 3]>,
    pub v2xx_identity_ascii: Option<String>,
    pub spindle_modbus_frames_verified: usize,
    pub spindle_last_rpm: Option<u16>,
}

/// Parses a `USBPcap` `.pcap` or `.pcapng` byte buffer into packets.
pub fn parse_usbpcap_bytes(data: &[u8]) -> Result<Vec<UsbPcapPacket>, ProtocolError> {
    if data.len() < 24 {
        return Err(ProtocolError::InvalidCaptureFormat(
            "fichier trop court (< 24 octets)".to_owned(),
        ));
    }
    let magic = &data[0..4];
    if magic == [0xD4, 0xC3, 0xB2, 0xA1] || magic == [0xA1, 0xB2, 0xC3, 0xD4] {
        parse_classic_pcap(data, magic == [0xD4, 0xC3, 0xB2, 0xA1])
    } else if magic == [0x0A, 0x0D, 0x0D, 0x0A] {
        Ok(parse_pcapng(data))
    } else {
        Err(ProtocolError::InvalidCaptureFormat(
            "en-tête PCAP/PCAPNG non reconnu".to_owned(),
        ))
    }
}

fn parse_classic_pcap(
    data: &[u8],
    little_endian: bool,
) -> Result<Vec<UsbPcapPacket>, ProtocolError> {
    let read_u32 = |slice: &[u8]| -> u32 {
        let arr: [u8; 4] = [slice[0], slice[1], slice[2], slice[3]];
        if little_endian {
            u32::from_le_bytes(arr)
        } else {
            u32::from_be_bytes(arr)
        }
    };
    let linktype = read_u32(&data[20..24]);
    if linktype != LINKTYPE_USBPCAP {
        return Err(ProtocolError::InvalidCaptureFormat(format!(
            "linktype {linktype} non supporté (attendu {LINKTYPE_USBPCAP})"
        )));
    }

    let mut packets = Vec::new();
    let mut off = 24_usize;
    while off + 16 <= data.len() {
        let seconds = read_u32(&data[off..off + 4]);
        let micros = read_u32(&data[off + 4..off + 8]);
        let incl_len = read_u32(&data[off + 8..off + 12]) as usize;
        off += 16;
        if off + incl_len > data.len() {
            break;
        }
        let ts = f64::from(seconds) + f64::from(micros) / 1_000_000.0;
        if let Some(pkt) = decode_usbpcap_record(ts, &data[off..off + incl_len]) {
            packets.push(pkt);
        }
        off += incl_len;
    }
    Ok(packets)
}

fn parse_pcapng(data: &[u8]) -> Vec<UsbPcapPacket> {
    let mut packets = Vec::new();
    let mut off = 0_usize;
    let mut linktype = 0_u32;

    while off + 12 <= data.len() {
        let btype = u32::from_le_bytes([data[off], data[off + 1], data[off + 2], data[off + 3]]);
        let blen = u32::from_le_bytes([data[off + 4], data[off + 5], data[off + 6], data[off + 7]])
            as usize;
        if blen < 12 || off + blen > data.len() {
            break;
        }
        let body = &data[off + 8..off + blen - 4];
        if btype == 1 && body.len() >= 2 {
            linktype = u32::from(u16::from_le_bytes([body[0], body[1]]));
        } else if btype == 6 && linktype == LINKTYPE_USBPCAP && body.len() >= 20 {
            let ts_hi = u64::from(u32::from_le_bytes([body[4], body[5], body[6], body[7]]));
            let ts_lo = u64::from(u32::from_le_bytes([body[8], body[9], body[10], body[11]]));
            let cap_len = u32::from_le_bytes([body[12], body[13], body[14], body[15]]) as usize;
            if 20 + cap_len <= body.len() {
                let raw_ts = (ts_hi << 32) | ts_lo;
                #[allow(clippy::cast_precision_loss)]
                let ts = (raw_ts as f64) / 1_000_000.0;
                if let Some(pkt) = decode_usbpcap_record(ts, &body[20..20 + cap_len]) {
                    packets.push(pkt);
                }
            }
        }
        off += blen;
    }
    packets
}

fn decode_usbpcap_record(timestamp_s: f64, raw: &[u8]) -> Option<UsbPcapPacket> {
    if raw.len() < 27 {
        return None;
    }
    let hdr_len = usize::from(u16::from_le_bytes([raw[0], raw[1]]));
    if hdr_len < 27 || hdr_len > raw.len() {
        return None;
    }
    let bus = u16::from_le_bytes([raw[17], raw[18]]);
    let device = u16::from_le_bytes([raw[19], raw[20]]);
    let endpoint = raw[21];
    let transfer_type = raw[22];
    let data_len = u32::from_le_bytes([raw[23], raw[24], raw[25], raw[26]]) as usize;
    if hdr_len + data_len > raw.len() {
        return None;
    }
    Some(UsbPcapPacket {
        timestamp_s,
        bus,
        device,
        endpoint,
        transfer_type,
        payload: raw[hdr_len..hdr_len + data_len].to_vec(),
    })
}

/// Replays a `USBPcap` file from disk through the strict V2xx (`COM6`) and Modbus (`COM7`) codecs.
pub fn replay_capture_file(path: &Path) -> Result<CaptureReplayReport, ProtocolError> {
    let bytes = std::fs::read(path).map_err(|err| ProtocolError::Io(err.to_string()))?;
    let packets = parse_usbpcap_bytes(&bytes)?;
    replay_usbpcap_packets(&packets)
}

/// Replays parsed `USBPcap` packets, failing closed on any checksum, CRC, or step-opcode error.
pub fn replay_usbpcap_packets(
    packets: &[UsbPcapPacket],
) -> Result<CaptureReplayReport, ProtocolError> {
    let duration_s = match (packets.first(), packets.last()) {
        (Some(first), Some(last)) => (last.timestamp_s - first.timestamp_s).max(0.0),
        _ => 0.0,
    };

    let mut report = CaptureReplayReport {
        total_usb_packets: packets.len(),
        duration_s,
        v2xx_control_commands: 0,
        v2xx_status50_frames: 0,
        v2xx_identity_frames: 0,
        v2xx_motion_blocks_verified: 0,
        v2xx_motion_acks: 0,
        v2xx_motion_runs_decoded: 0,
        v2xx_last_xyz_steps: None,
        v2xx_identity_ascii: None,
        spindle_modbus_frames_verified: 0,
        spindle_last_rpm: None,
    };

    let mut active_stream = Vec::<u8>::new();
    let mut modbus_chunks = Vec::<(f64, bool, Vec<u8>)>::new();

    for pkt in packets {
        if pkt.transfer_type != USBPCAP_TRANSFER_BULK || pkt.payload.is_empty() {
            continue;
        }
        if pkt.device == 2 {
            process_v2xx_bulk(pkt, &mut active_stream, &mut report)?;
        } else if pkt.device == 3 {
            if let Some(last) = modbus_chunks.last_mut() {
                if last.1 == pkt.is_in() && (pkt.timestamp_s - last.0) < 0.08 {
                    last.0 = pkt.timestamp_s;
                    last.2.extend_from_slice(&pkt.payload);
                    continue;
                }
            }
            modbus_chunks.push((pkt.timestamp_s, pkt.is_in(), pkt.payload.clone()));
        }
    }

    flush_motion_stream(&mut active_stream, &mut report)?;

    for (_, is_in, frame) in &modbus_chunks {
        verify_modbus_crc(frame)?;
        report.spindle_modbus_frames_verified += 1;
        if *is_in && frame.len() == 7 {
            if let Ok(rpm) = decode_read_rpm_response(frame, 0x01) {
                report.spindle_last_rpm = Some(rpm);
            }
        } else if *is_in && frame.len() == 8 {
            decode_write_rpm_ack(frame, 0x01)?;
        }
    }

    Ok(report)
}

fn process_v2xx_bulk(
    pkt: &UsbPcapPacket,
    active_stream: &mut Vec<u8>,
    report: &mut CaptureReplayReport,
) -> Result<(), ProtocolError> {
    if pkt.is_in() {
        match pkt.payload.len() {
            50 => {
                flush_motion_stream(active_stream, report)?;
                let status = V2xxStatus50::decode(&pkt.payload)?;
                report.v2xx_status50_frames += 1;
                report.v2xx_last_xyz_steps = Some(status.axis_steps);
            }
            6 => {
                let _ = V2xxMotionAck6::decode(&pkt.payload)?;
                report.v2xx_motion_acks += 1;
            }
            64 => {
                report.v2xx_identity_frames += 1;
                report.v2xx_identity_ascii =
                    Some(String::from_utf8_lossy(&pkt.payload).trim().to_owned());
            }
            other => {
                return Err(ProtocolError::InvalidFrameLength {
                    context: "V2xx BULK IN",
                    expected: 50,
                    actual: other,
                });
            }
        }
    } else {
        match pkt.payload.len() {
            6 | 38 => {
                flush_motion_stream(active_stream, report)?;
                let _ = V2xxControlCommand::decode(&pkt.payload)?;
                report.v2xx_control_commands += 1;
            }
            128 | 192 | 1024 => {
                let payload = verify_motion_block(&pkt.payload)?;
                active_stream.extend_from_slice(payload);
                report.v2xx_motion_blocks_verified += 1;
            }
            other => {
                return Err(ProtocolError::InvalidFrameLength {
                    context: "V2xx BULK OUT",
                    expected: 6,
                    actual: other,
                });
            }
        }
    }
    Ok(())
}

fn flush_motion_stream(
    active_stream: &mut Vec<u8>,
    report: &mut CaptureReplayReport,
) -> Result<(), ProtocolError> {
    if !active_stream.is_empty() {
        let _ = decode_step_stream(active_stream)?;
        report.v2xx_motion_runs_decoded += 1;
        active_stream.clear();
    }
    Ok(())
}
