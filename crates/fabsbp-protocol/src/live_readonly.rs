//! Strictly read-only live USB transport for `M4.1` (`R-005`, `LEVEL 2 — READ-ONLY LIVE`).
//!
//! Safety guarantees enforced by construction:
//! - Passive USB device enumeration (`list_shopbot_usb_devices`) is permitted at `LEVEL 0`
//!   and never opens a USB device or claims an interface.
//! - Live probing (`probe_v2xx_read_only`, `probe_spindle_read_only`) requires
//!   `HardwareAuthorityLevel::Level2ReadOnlyLive` via `ensure_authority`.
//! - This module ONLY encodes and emits the three commands proven strictly read-only in `M2`:
//!   1. `V2xx`: `80 40 ff ff ff ff` (`ReadIdentity64`, returns 64-byte ASCII string)
//!   2. `V2xx`: `e0 ff ff ff ff ff` (`PollStatus`, returns 50-byte `ST50`)
//!   3. `SpindleControl`: `01 03 00 23 00 01 75 c0` (Modbus RTU `FC 0x03`, reg `0x0023`)
//! - It is structurally impossible for this module to emit motion blocks, `0xF0` output writes,
//!   `0x81` register writes, `0xF9` stream config, or Modbus `FC 0x10` RPM writes.
//! - On macOS, a RAII `caffeinate` child process blocks idle system sleep for the duration
//!   of the live read-only session and exits automatically on drop.

use crate::spindle_modbus::{
    decode_read_holding_outcome, decode_read_rpm_response, encode_read_holding_register,
    encode_read_rpm_request, ModbusReadOutcome, SPINDLE_MODBUS_SLAVE,
};
use crate::v2xx::{
    V2xxControlCommand, V2xxStatus50, SHOPBOT_USB_PID, SHOPBOT_USB_VID, V2XX_FIRMWARE_222,
};
use crate::{ensure_authority, ControllerTransport, ProtocolError};
use fabsbp_core::HardwareAuthorityLevel;
use nusb::transfer::{Buffer, Bulk, ControlOut, ControlType, In, Out, Recipient};
use nusb::{DeviceInfo, Endpoint, Interface, MaybeFuture};
use serde::{Deserialize, Serialize};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

const EP_BULK_OUT: u8 = 0x01;
const EP_BULK_IN: u8 = 0x81;
const CONTROL_TIMEOUT: Duration = Duration::from_millis(500);
pub(crate) const IO_TIMEOUT: Duration = Duration::from_millis(1_000);

/// Functional role of a discovered ShopBot CP210x (`0x10C4:0x83C4`) USB interface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShopBotUsbRole {
    /// Main V2xx motion controller (`SHOPBOTCONTROLLER…`, `COM6` under Windows, `921 600 bps`).
    V2xxController,
    /// `SpindleControl` Modbus RTU adapter (`SPINDLECONTROL…`, `COM7` under Windows, `9 600 bps`).
    SpindleControl,
    /// Unrecognized serial string on `0x10C4:0x83C4` — refused for automatic open.
    UnknownShopBotCp210x,
}

/// Classifies a `0x10C4:0x83C4` device strictly by its USB serial string.
pub fn classify_shopbot_serial(serial: Option<&str>) -> ShopBotUsbRole {
    let Some(s) = serial else {
        return ShopBotUsbRole::UnknownShopBotCp210x;
    };
    let upper = s.trim().to_ascii_uppercase();
    if upper.starts_with("SHOPBOTCONTROLLER") {
        ShopBotUsbRole::V2xxController
    } else if upper.starts_with("SPINDLECONTROL") {
        ShopBotUsbRole::SpindleControl
    } else {
        ShopBotUsbRole::UnknownShopBotCp210x
    }
}

/// Metadata of a ShopBot USB device obtained passively without opening the interface.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiscoveredShopBotUsb {
    pub role: ShopBotUsbRole,
    pub vendor_id: u16,
    pub product_id: u16,
    pub serial_number: Option<String>,
    pub manufacturer: Option<String>,
    pub product: Option<String>,
    pub bus_id: String,
    pub device_address: u8,
}

/// Configuration for a `LEVEL 2` read-only V2xx probe session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct V2xxReadOnlyProbeConfig {
    /// Number of `0xE0` status polls to execute (minimum 1).
    pub poll_count: usize,
    /// Delay between consecutive `0xE0` polls in milliseconds.
    pub poll_interval_ms: u64,
}

impl Default for V2xxReadOnlyProbeConfig {
    fn default() -> Self {
        Self {
            poll_count: 10,
            poll_interval_ms: 150,
        }
    }
}

/// One decoded `ST50` sample captured during a read-only probe session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct V2xxPollSample {
    pub poll_index: usize,
    pub elapsed_ms: u64,
    pub status: V2xxStatus50,
    pub inputs_changed_since_prev: bool,
}

/// Complete report returned by a `LEVEL 2` V2xx read-only probe.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct V2xxReadOnlyProbeReport {
    pub device: DiscoveredShopBotUsb,
    pub sleep_inhibitor_active: bool,
    pub identity_raw_hex: String,
    pub identity_ascii: String,
    pub firmware_matches_222: bool,
    pub samples: Vec<V2xxPollSample>,
    pub outputs_remained_zero: bool,
    pub positions_remained_stationary: bool,
}

/// Complete report returned by a `LEVEL 2` `SpindleControl` Modbus RTU read-only probe.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpindleReadOnlyProbeReport {
    pub device: DiscoveredShopBotUsb,
    pub sleep_inhibitor_active: bool,
    pub slave_address: u8,
    pub reported_rpm: u16,
}

/// Descriptor implementing `ControllerTransport` for the `M4.1` read-only transport.
#[derive(Debug, Default, Clone, Copy)]
pub struct ReadOnlyUsbTransport;

impl ControllerTransport for ReadOnlyUsbTransport {
    fn transport_name(&self) -> &'static str {
        "nusb-cp210x-readonly"
    }

    fn max_authority(&self) -> HardwareAuthorityLevel {
        HardwareAuthorityLevel::Level2ReadOnlyLive
    }
}

/// Passively enumerates connected ShopBot CP210x (`0x10C4:0x83C4`) USB devices.
///
/// Safe at `LEVEL 0`: never opens a device or sends any USB transfer.
pub fn list_shopbot_usb_devices() -> Result<Vec<DiscoveredShopBotUsb>, ProtocolError> {
    let devices = nusb::list_devices()
        .wait()
        .map_err(|e| ProtocolError::Io(format!("énumération USB impossible : {e}")))?;

    let mut found = Vec::new();
    for info in devices {
        if info.vendor_id() == SHOPBOT_USB_VID && info.product_id() == SHOPBOT_USB_PID {
            found.push(discovered_from_info(&info));
        }
    }
    Ok(found)
}

/// Runs a strictly read-only `LEVEL 2` probe on the connected ShopBot V2xx controller.
///
/// Only emits `0x80 40` (`ReadIdentity64`) and `poll_count` × `0xE0` (`PollStatus`),
/// and invokes `on_sample` after each poll so operators can observe live input transitions
/// (e.g. touching Z-plate `IN1` or pressing `IN5`) without moving the machine.
pub fn probe_v2xx_read_only<F>(
    authority: HardwareAuthorityLevel,
    config: V2xxReadOnlyProbeConfig,
    mut on_sample: F,
) -> Result<V2xxReadOnlyProbeReport, ProtocolError>
where
    F: FnMut(&V2xxPollSample),
{
    ensure_authority(authority, HardwareAuthorityLevel::Level2ReadOnlyLive)?;
    let sleep_guard = SleepInhibitor::acquire();
    let (info, discovered) = find_unique_device(ShopBotUsbRole::V2xxController)?;

    let mut link = Cp210xReadOnlyLink::open_v2xx(&info)?;
    let started = Instant::now();

    // 1. Read 64-byte ASCII controller identity (`80 40 ff ff ff ff`).
    let id_cmd = V2xxControlCommand::ReadIdentity64.encode();
    link.bulk_write(&id_cmd)?;
    let id_bytes = link.bulk_read_exact(64, IO_TIMEOUT)?;
    let identity_raw_hex = encode_hex(&id_bytes);
    let identity_ascii = sanitize_ascii(&id_bytes);

    // 2. Poll `ST50` (`e0 ff ff ff ff ff`) `poll_count` times.
    let poll_cmd = V2xxControlCommand::PollStatus.encode();
    let count = config.poll_count.max(1);
    let mut samples = Vec::with_capacity(count);
    let mut prev_inputs: Option<(u8, u8)> = None;
    let mut first_steps: Option<[i32; 3]> = None;
    let mut outputs_remained_zero = true;
    let mut positions_remained_stationary = true;

    for idx in 1..=count {
        link.bulk_write(&poll_cmd)?;
        let st_bytes = link.bulk_read_exact(50, IO_TIMEOUT)?;
        let status = V2xxStatus50::decode(&st_bytes)?;
        let cur_inputs = (status.inputs_low, status.inputs_high);
        let inputs_changed = prev_inputs.is_some_and(|prev| prev != cur_inputs);
        prev_inputs = Some(cur_inputs);

        if status.outputs_low != 0 {
            outputs_remained_zero = false;
        }
        if let Some(base) = first_steps {
            if status.axis_steps != base {
                positions_remained_stationary = false;
            }
        } else {
            first_steps = Some(status.axis_steps);
        }

        let elapsed_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
        let sample = V2xxPollSample {
            poll_index: idx,
            elapsed_ms,
            status,
            inputs_changed_since_prev: inputs_changed,
        };
        on_sample(&sample);
        samples.push(sample);

        if idx < count && config.poll_interval_ms > 0 {
            thread::sleep(Duration::from_millis(config.poll_interval_ms));
        }
    }

    let firmware_matches_222 = samples
        .first()
        .is_some_and(|s| s.status.firmware_version == V2XX_FIRMWARE_222);

    // Explicit drop closes CP210x cleanly (`IFC_ENABLE = 0`) before releasing sleep guard.
    drop(link);
    let sleep_inhibitor_active = sleep_guard.is_active();
    drop(sleep_guard);

    Ok(V2xxReadOnlyProbeReport {
        device: discovered,
        sleep_inhibitor_active,
        identity_raw_hex,
        identity_ascii,
        firmware_matches_222,
        samples,
        outputs_remained_zero,
        positions_remained_stationary,
    })
}

/// Result of a single read-only Modbus `FC 0x03` register query during `M15` Phase 0 scan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpindleRegisterProbeEntry {
    pub register: u16,
    pub outcome: Option<ModbusReadOutcome>,
    pub error: Option<String>,
}

/// Report returned by a strictly read-only `LEVEL 2` Modbus register scan on `SpindleControl` (`COM7`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpindleRegisterScanReport {
    pub device: DiscoveredShopBotUsb,
    pub sleep_inhibitor_active: bool,
    pub slave_address: u8,
    pub entries: Vec<SpindleRegisterProbeEntry>,
}

/// Runs a strictly read-only `LEVEL 2` Modbus RTU scan (`FC 0x03` ONLY) across candidate
/// monitoring registers on `SpindleControl` (`COM7`) to empirically identify `RUN`, actual
/// output frequency/RPM, output current/motor load, and VFD fault registers (`M15` Phase 0).
///
/// Structurally impossible to emit any write (`FC 0x06`/`FC 0x10`) or `0xF0` output command.
pub fn probe_spindle_scan_registers(
    authority: HardwareAuthorityLevel,
    registers: &[u16],
) -> Result<SpindleRegisterScanReport, ProtocolError> {
    ensure_authority(authority, HardwareAuthorityLevel::Level2ReadOnlyLive)?;
    let sleep_guard = SleepInhibitor::acquire();
    let (info, discovered) = find_unique_device(ShopBotUsbRole::SpindleControl)?;

    let mut link = Cp210xReadOnlyLink::open_spindle(&info)?;
    let mut entries = Vec::with_capacity(registers.len());
    for &reg in registers {
        let req = encode_read_holding_register(SPINDLE_MODBUS_SLAVE, reg);
        let entry = match link.bulk_write(&req) {
            Ok(()) => match link.bulk_read_modbus_reply(Duration::from_millis(400)) {
                Ok(frame) => match decode_read_holding_outcome(&frame, SPINDLE_MODBUS_SLAVE) {
                    Ok(outcome) => SpindleRegisterProbeEntry {
                        register: reg,
                        outcome: Some(outcome),
                        error: None,
                    },
                    Err(err) => SpindleRegisterProbeEntry {
                        register: reg,
                        outcome: None,
                        error: Some(err.to_string()),
                    },
                },
                Err(err) => SpindleRegisterProbeEntry {
                    register: reg,
                    outcome: None,
                    error: Some(err.to_string()),
                },
            },
            Err(err) => SpindleRegisterProbeEntry {
                register: reg,
                outcome: None,
                error: Some(err.to_string()),
            },
        };
        entries.push(entry);
        thread::sleep(Duration::from_millis(25));
    }

    drop(link);
    let sleep_inhibitor_active = sleep_guard.is_active();
    drop(sleep_guard);

    Ok(SpindleRegisterScanReport {
        device: discovered,
        sleep_inhibitor_active,
        slave_address: SPINDLE_MODBUS_SLAVE,
        entries,
    })
}

/// Runs a strictly read-only `LEVEL 2` Modbus RTU probe (`FC 0x03`, reg `0x0023`) on `SpindleControl`.
pub fn probe_spindle_read_only(
    authority: HardwareAuthorityLevel,
) -> Result<SpindleReadOnlyProbeReport, ProtocolError> {
    ensure_authority(authority, HardwareAuthorityLevel::Level2ReadOnlyLive)?;
    let sleep_guard = SleepInhibitor::acquire();
    let (info, discovered) = find_unique_device(ShopBotUsbRole::SpindleControl)?;

    let mut link = Cp210xReadOnlyLink::open_spindle(&info)?;
    let req = encode_read_rpm_request(SPINDLE_MODBUS_SLAVE);
    link.bulk_write(&req)?;
    let resp = link.bulk_read_exact(7, IO_TIMEOUT)?;
    let reported_rpm = decode_read_rpm_response(&resp, SPINDLE_MODBUS_SLAVE)?;

    drop(link);
    let sleep_inhibitor_active = sleep_guard.is_active();
    drop(sleep_guard);

    Ok(SpindleReadOnlyProbeReport {
        device: discovered,
        sleep_inhibitor_active,
        slave_address: SPINDLE_MODBUS_SLAVE,
        reported_rpm,
    })
}

fn discovered_from_info(info: &DeviceInfo) -> DiscoveredShopBotUsb {
    let serial_number = info.serial_number().map(ToOwned::to_owned);
    let role = classify_shopbot_serial(serial_number.as_deref());
    DiscoveredShopBotUsb {
        role,
        vendor_id: info.vendor_id(),
        product_id: info.product_id(),
        serial_number,
        manufacturer: info.manufacturer_string().map(ToOwned::to_owned),
        product: info.product_string().map(ToOwned::to_owned),
        bus_id: info.bus_id().to_owned(),
        device_address: info.device_address(),
    }
}

pub(crate) fn find_unique_device(
    target_role: ShopBotUsbRole,
) -> Result<(DeviceInfo, DiscoveredShopBotUsb), ProtocolError> {
    let devices = nusb::list_devices()
        .wait()
        .map_err(|e| ProtocolError::Io(format!("énumération USB impossible : {e}")))?;

    let mut matches: Vec<(DeviceInfo, DiscoveredShopBotUsb)> = Vec::new();
    for info in devices {
        if info.vendor_id() == SHOPBOT_USB_VID && info.product_id() == SHOPBOT_USB_PID {
            let discovered = discovered_from_info(&info);
            if discovered.role == target_role {
                matches.push((info, discovered));
            }
        }
    }

    match matches.len() {
        0 => Err(ProtocolError::Io(format!(
            "aucun périphérique USB ShopBot de rôle {target_role:?} (VID 0x10C4 / PID 0x83C4) détecté"
        ))),
        1 => Ok(matches.remove(0)),
        n => Err(ProtocolError::Io(format!(
            "{n} périphériques USB ShopBot de rôle {target_role:?} détectés ; ouverture refusée par sécurité (ambiguïté)"
        ))),
    }
}

/// Minimal CP210x USB bulk link configured with the exact M2 vendor control sequence.
pub(crate) struct Cp210xReadOnlyLink {
    interface: Interface,
    ep_out: Endpoint<Bulk, Out>,
    ep_in: Endpoint<Bulk, In>,
}

impl Cp210xReadOnlyLink {
    fn open_base(info: &DeviceInfo) -> Result<Self, ProtocolError> {
        let device = info
            .open()
            .wait()
            .map_err(|e| ProtocolError::Io(format!("ouverture périphérique USB refusée : {e}")))?;

        // On macOS IOKit, vendor-class devices may not have configuration 1 active automatically.
        if device.active_configuration().is_err() {
            device.set_configuration(1).wait().map_err(|e| {
                ProtocolError::Io(format!("activation configuration USB 1 impossible : {e}"))
            })?;
        }

        let interface = device.claim_interface(0).wait().map_err(|e| {
            ProtocolError::Io(format!(
                "réclamation interface USB 0 impossible (vérifier qu'aucun autre processus n'utilise le contrôleur) : {e}"
            ))
        })?;

        let ep_out = interface
            .endpoint::<Bulk, Out>(EP_BULK_OUT)
            .map_err(|e| ProtocolError::Io(format!("endpoint BULK OUT 0x01 indisponible : {e}")))?;
        let ep_in = interface
            .endpoint::<Bulk, In>(EP_BULK_IN)
            .map_err(|e| ProtocolError::Io(format!("endpoint BULK IN 0x81 indisponible : {e}")))?;

        Ok(Self {
            interface,
            ep_out,
            ep_in,
        })
    }

    /// Exact M2 `COM6` V2xx CP210x initialization (`921 600 bps 8N1`, DTR=0, RTS=0).
    pub(crate) fn open_v2xx(info: &DeviceInfo) -> Result<Self, ProtocolError> {
        let link = Self::open_base(info)?;
        link.vendor_out(0x11, 0x0000, &[])?; // RESET
        link.vendor_out(0x00, 0x0001, &[])?; // IFC_ENABLE = 1
        link.vendor_out(0x01, 0x0004, &[])?; // SET_BAUDDIV = 4 (921 600 bps)
        link.vendor_out(0x03, 0x0800, &[])?; // SET_LINE_CTL = 8N1
        link.vendor_out(0x07, 0x0200, &[])?; // SET_MHS (RTS=0)
        link.vendor_out(0x07, 0x0100, &[])?; // SET_MHS (DTR=0)
        link.vendor_out(0x19, 0x0000, &[0x00, 0x00, 0x00, 0x00, 0x11, 0x13])?; // SET_CHARS
        link.vendor_out(
            0x13,
            0x0000,
            &[
                0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x80, 0x10, 0x00, 0x00, 0x00, 0x10, 0x00,
                0x00, 0x00,
            ],
        )?; // SET_FLOW
        link.vendor_out(0x12, 0x0008, &[])?; // PURGE RX FIFO
        Ok(link)
    }

    /// Exact M2 `COM7` `SpindleControl` CP210x initialization (`9 600 bps 8N1`, DTR=1, RTS=1).
    pub(crate) fn open_spindle(info: &DeviceInfo) -> Result<Self, ProtocolError> {
        let link = Self::open_base(info)?;
        link.vendor_out(0x11, 0x0000, &[])?; // RESET
        link.vendor_out(0x00, 0x0001, &[])?; // IFC_ENABLE = 1
        link.vendor_out(0x01, 0x0180, &[])?; // SET_BAUDDIV = 0x0180 (9 600 bps)
        link.vendor_out(0x03, 0x0800, &[])?; // SET_LINE_CTL = 8N1
        link.vendor_out(0x07, 0x0202, &[])?; // SET_MHS (RTS=1)
        link.vendor_out(0x07, 0x0101, &[])?; // SET_MHS (DTR=1)
        link.vendor_out(
            0x13,
            0x0000,
            &[
                0x01, 0x00, 0x00, 0x00, 0x40, 0x00, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01,
                0x00, 0x00,
            ],
        )?; // SET_FLOW
        link.vendor_out(0x12, 0x0008, &[])?; // PURGE RX FIFO
        Ok(link)
    }

    pub(crate) fn vendor_out(
        &self,
        request: u8,
        value: u16,
        data: &[u8],
    ) -> Result<(), ProtocolError> {
        self.interface
            .control_out(
                ControlOut {
                    control_type: ControlType::Vendor,
                    recipient: Recipient::Interface,
                    request,
                    value,
                    index: 0,
                    data,
                },
                CONTROL_TIMEOUT,
            )
            .wait()
            .map_err(|e| {
                ProtocolError::Io(format!(
                    "requête de contrôle CP210x 0x{request:02X} (wValue=0x{value:04X}) échouée : {e}"
                ))
            })
    }

    pub(crate) fn bulk_write(&mut self, bytes: &[u8]) -> Result<(), ProtocolError> {
        let completion = self
            .ep_out
            .transfer_blocking(Buffer::from(bytes.to_vec()), IO_TIMEOUT);
        completion
            .status
            .map_err(|e| ProtocolError::Io(format!("écriture USB BULK OUT échouée : {e}")))?;
        Ok(())
    }

    pub(crate) fn bulk_read_exact(
        &mut self,
        expected_len: usize,
        timeout: Duration,
    ) -> Result<Vec<u8>, ProtocolError> {
        let max_pkt = self.ep_in.max_packet_size().max(64);
        let deadline = Instant::now() + timeout;
        let mut acc = Vec::with_capacity(expected_len);

        while acc.len() < expected_len {
            let Some(remaining) = deadline.checked_duration_since(Instant::now()) else {
                break;
            };
            if remaining.is_zero() {
                break;
            }
            let completion = self
                .ep_in
                .transfer_blocking(Buffer::new(max_pkt), remaining);
            completion
                .status
                .map_err(|e| ProtocolError::Io(format!("lecture USB BULK IN échouée : {e}")))?;
            acc.extend_from_slice(&completion.buffer);
        }

        if acc.len() < expected_len {
            return Err(ProtocolError::InvalidFrameLength {
                context: "USB BULK IN read-only",
                expected: expected_len,
                actual: acc.len(),
            });
        }
        acc.truncate(expected_len);
        Ok(acc)
    }

    /// Reads either a 5-byte Modbus exception (`0x83`) or a 7-byte `FC 0x03` single-register reply.
    pub(crate) fn bulk_read_modbus_reply(
        &mut self,
        timeout: Duration,
    ) -> Result<Vec<u8>, ProtocolError> {
        let max_pkt = self.ep_in.max_packet_size().max(64);
        let deadline = Instant::now() + timeout;
        let mut acc = Vec::with_capacity(8);

        loop {
            if acc.len() >= 5 && acc[1] == 0x83 {
                acc.truncate(5);
                return Ok(acc);
            }
            if acc.len() >= 7 {
                acc.truncate(7);
                return Ok(acc);
            }
            let Some(remaining) = deadline.checked_duration_since(Instant::now()) else {
                break;
            };
            if remaining.is_zero() {
                break;
            }
            let completion = self
                .ep_in
                .transfer_blocking(Buffer::new(max_pkt), remaining);
            completion
                .status
                .map_err(|e| ProtocolError::Io(format!("lecture Modbus BULK IN échouée : {e}")))?;
            acc.extend_from_slice(&completion.buffer);
        }

        Err(ProtocolError::InvalidFrameLength {
            context: "Modbus FC 0x03 read-only reply",
            expected: 7,
            actual: acc.len(),
        })
    }
}

/// Minimal byte-level transport trait abstracting the CP210x V2xx USB link so the real
/// worker loop and `execute_dry_run_job` can be exercised end-to-end against a deterministic
/// fake V2xx wire simulator without real USB hardware (`AUD-001`, `AUD-002`, `AUD-005`).
pub trait V2xxByteLink: Send {
    fn bulk_write(&mut self, bytes: &[u8]) -> Result<(), ProtocolError>;
    fn bulk_read_exact(
        &mut self,
        expected_len: usize,
        timeout: Duration,
    ) -> Result<Vec<u8>, ProtocolError>;
    fn vendor_out(&mut self, request: u8, value: u16, data: &[u8]) -> Result<(), ProtocolError>;
}

impl V2xxByteLink for Cp210xReadOnlyLink {
    fn bulk_write(&mut self, bytes: &[u8]) -> Result<(), ProtocolError> {
        Self::bulk_write(self, bytes)
    }

    fn bulk_read_exact(
        &mut self,
        expected_len: usize,
        timeout: Duration,
    ) -> Result<Vec<u8>, ProtocolError> {
        Self::bulk_read_exact(self, expected_len, timeout)
    }

    fn vendor_out(&mut self, request: u8, value: u16, data: &[u8]) -> Result<(), ProtocolError> {
        Self::vendor_out(self, request, value, data)
    }
}

impl Drop for Cp210xReadOnlyLink {
    fn drop(&mut self) {
        // Best-effort clean CP210x disable (`IFC_ENABLE = 0`), mirroring SB3 exit.
        let _ = self.vendor_out(0x00, 0x0000, &[]);
    }
}

/// RAII macOS idle-sleep inhibitor (`caffeinate -i -w <pid>`), zero `unsafe`.
pub(crate) struct SleepInhibitor {
    child: Option<Child>,
}

impl SleepInhibitor {
    pub(crate) const fn inactive() -> Self {
        Self { child: None }
    }

    pub(crate) fn acquire() -> Self {
        #[cfg(target_os = "macos")]
        {
            let pid = std::process::id().to_string();
            let child = Command::new("caffeinate")
                .args(["-i", "-w", &pid])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .ok();
            Self { child }
        }
        #[cfg(not(target_os = "macos"))]
        {
            Self { child: None }
        }
    }

    pub(crate) const fn is_active(&self) -> bool {
        self.child.is_some()
    }
}

impl Drop for SleepInhibitor {
    fn drop(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

fn encode_hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(out, "{byte:02x}");
    }
    out
}

pub(crate) fn sanitize_ascii(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|&b| {
            if b.is_ascii_graphic() || b == b' ' {
                char::from(b)
            } else {
                '.'
            }
        })
        .collect::<String>()
        .trim_end_matches('.')
        .to_owned()
}
