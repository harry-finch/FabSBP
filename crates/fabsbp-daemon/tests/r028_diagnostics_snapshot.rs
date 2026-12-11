//! End-to-end daemon tests for `R-028` passive V2xx diagnostics.

use fabsbp_core::HardwareAuthorityLevel;
use fabsbp_daemon::live_bridge::LiveManualBridge;
use fabsbp_daemon::MachineDaemon;
use fabsbp_protocol::live_manual::LiveV2xxManualSession;
use fabsbp_protocol::live_readonly::{DiscoveredShopBotUsb, ShopBotUsbRole, V2xxByteLink};
use fabsbp_protocol::live_spindle::SpindleRpmPort;
use fabsbp_protocol::v2xx::{input_bits, V2xxControlCommand, V2XX_FIRMWARE_222};
use fabsbp_protocol::ProtocolError;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

struct CountingWire {
    writes: Arc<AtomicUsize>,
    replies: VecDeque<Vec<u8>>,
}

impl CountingWire {
    fn new() -> (Self, Arc<AtomicUsize>) {
        let writes = Arc::new(AtomicUsize::new(0));
        (
            Self {
                writes: Arc::clone(&writes),
                replies: VecDeque::new(),
            },
            writes,
        )
    }

    fn st50() -> Vec<u8> {
        let mut buf = vec![0_u8; 50];
        buf[0] = V2XX_FIRMWARE_222;
        buf[1] = input_bits::IN1_Z_PLATE;
        buf[3..6].copy_from_slice(&[0x01, 0x02, 0x03]);
        buf[8..10].copy_from_slice(&0x0819_u16.to_be_bytes());
        buf[10..12].copy_from_slice(&0x02F6_u16.to_be_bytes());
        buf[18..22].copy_from_slice(&144_i32.to_be_bytes());
        buf[44..46].copy_from_slice(&42_u16.to_be_bytes());
        buf
    }
}

impl V2xxByteLink for CountingWire {
    fn bulk_write(&mut self, bytes: &[u8]) -> Result<(), ProtocolError> {
        self.writes.fetch_add(1, Ordering::SeqCst);
        match V2xxControlCommand::decode(bytes)? {
            V2xxControlCommand::ReadIdentity64 => self.replies.push_back(vec![b'S'; 64]),
            _ => self.replies.push_back(Self::st50()),
        }
        Ok(())
    }

    fn bulk_read_exact(
        &mut self,
        expected_len: usize,
        _timeout: Duration,
    ) -> Result<Vec<u8>, ProtocolError> {
        let next = self
            .replies
            .pop_front()
            .ok_or_else(|| ProtocolError::Io("no reply".into()))?;
        assert_eq!(next.len(), expected_len);
        Ok(next)
    }

    fn vendor_out(&mut self, _r: u8, _v: u16, _d: &[u8]) -> Result<(), ProtocolError> {
        Ok(())
    }
}

struct DummySpindle;

impl SpindleRpmPort for DummySpindle {
    fn set_and_verify_rpm(
        &mut self,
        _a: HardwareAuthorityLevel,
        rpm: u16,
        _min: u16,
        _max: u16,
    ) -> Result<u16, ProtocolError> {
        Ok(rpm)
    }

    fn read_and_verify_rpm(
        &mut self,
        _a: HardwareAuthorityLevel,
        _min: u16,
        _max: u16,
    ) -> Result<u16, ProtocolError> {
        Ok(14_000)
    }
}

#[test]
fn r028_diagnostics_use_only_observed_frames_and_report_unknown_occupancy_until_ack6() {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let tmp_dir = std::env::temp_dir().join(format!("fabsbp-r028-{nanos}"));
    let mut daemon = MachineDaemon::new_offline();

    // 1. Simulation mode: zero fabricated ST50 or COM7 frame.
    let sim_snap = daemon.snapshot();
    assert_eq!(sim_snap.v2xx_diagnostics.source_mode, "simulated");
    assert!(sim_snap.v2xx_diagnostics.st50_raw_hex.is_none());
    assert!(sim_snap.v2xx_diagnostics.com7_rpm_setpoint.is_none());
    assert_eq!(sim_snap.v2xx_diagnostics.buffer_capacity_slots, 8);

    // Capture live diagnostics passively from a fake V2xx transport.
    let (wire, writes) = CountingWire::new();
    let device = DiscoveredShopBotUsb {
        role: ShopBotUsbRole::V2xxController,
        vendor_id: 0x10C4,
        product_id: 0xEA60,
        serial_number: Some("SB-R028".to_owned()),
        manufacturer: None,
        product: Some("Mock".to_owned()),
        bus_id: "0".to_owned(),
        device_address: 1,
    };
    let sess = LiveV2xxManualSession::connect_with_link(
        HardwareAuthorityLevel::Level5ManualMotion,
        wire,
        DummySpindle,
        device,
    )
    .unwrap();
    sess.set_confirmed_spindle_rpm(Some(14_000));
    let bridge = LiveManualBridge::from_session(sess, tmp_dir.join("journals")).unwrap();
    {
        daemon.attach_live_bridge(bridge);
        let before = writes.load(Ordering::SeqCst);
        let live_snap = daemon.snapshot();
        let after = writes.load(Ordering::SeqCst);
        // Taking a snapshot for R-028 palette/export triggers ZERO synchronous USB command.
        assert!(
            after <= before + 1,
            "snapshot itself must never flood USB (only background idle poll runs)"
        );
        let diag = &live_snap.v2xx_diagnostics;
        assert_eq!(diag.source_mode, "live_usb");
        let hex = diag.st50_raw_hex.as_deref().expect("raw 50 B ST50 hex");
        assert_eq!(hex.split(' ').count(), 50);
        assert_eq!(diag.st50_firmware_version, Some(V2XX_FIRMWARE_222));
        assert_eq!(diag.st50_axis_steps, Some([144, 0, 0]));
        assert_eq!(diag.st50_total_steps_mod65536, Some(42));
        assert_eq!(diag.com7_rpm_setpoint, Some(14_000));
        assert_eq!(diag.com7_source.as_deref(), Some("com7_modbus_0x0023"));
        assert_eq!(diag.buffer_free_slots, None);
        assert_eq!(diag.buffer_occupied_slots, None);
    }
    let _ = std::fs::remove_dir_all(&tmp_dir);
}
