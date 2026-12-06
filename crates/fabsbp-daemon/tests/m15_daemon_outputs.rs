//! Daemon-level `M15` (`LEVEL 7`) output isolation tests (`Action 3`).
//!
//! Uses a qualified dust-extraction profile (`wired = true`, `output_pin = Confirmed(5)`) wired
//! through [`LiveManualBridge::from_session`] and a fake V2xx byte link to prove that activating
//! dust extraction sets ONLY its own `OUT5` bit against fresh live `ST50[49]` and NEVER copies
//! or revives a previously active spindle (`OUT1 | OUT4`) bit.

use fabsbp_core::HardwareAuthorityLevel;
use fabsbp_daemon::live_bridge::LiveManualBridge;
use fabsbp_profile::{parse_profile_toml, MachineProfile, MeasuredValue};
use fabsbp_protocol::live_manual::LiveV2xxManualSession;
use fabsbp_protocol::live_readonly::{DiscoveredShopBotUsb, ShopBotUsbRole, V2xxByteLink};
use fabsbp_protocol::live_spindle::SpindleRpmPort;
use fabsbp_protocol::v2xx::{input_bits, output_bits, V2xxControlCommand, V2XX_FIRMWARE_222};
use fabsbp_protocol::ProtocolError;
use std::collections::VecDeque;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

struct Wire {
    outputs_low: Arc<Mutex<u8>>,
    f0_history: Arc<Mutex<Vec<u8>>>,
    replies: VecDeque<Vec<u8>>,
}

type WireHandles = (Wire, Arc<Mutex<u8>>, Arc<Mutex<Vec<u8>>>);

impl Wire {
    fn new() -> WireHandles {
        let outputs_low = Arc::new(Mutex::new(0_u8));
        let f0_history = Arc::new(Mutex::new(Vec::new()));
        (
            Self {
                outputs_low: Arc::clone(&outputs_low),
                f0_history: Arc::clone(&f0_history),
                replies: VecDeque::new(),
            },
            outputs_low,
            f0_history,
        )
    }

    fn st50(&self) -> Vec<u8> {
        let mut buf = vec![0_u8; 50];
        buf[0] = V2XX_FIRMWARE_222;
        buf[1] = input_bits::IN1_Z_PLATE;
        buf[49] = *self.outputs_low.lock().unwrap();
        buf
    }
}

impl V2xxByteLink for Wire {
    fn bulk_write(&mut self, bytes: &[u8]) -> Result<(), ProtocolError> {
        match V2xxControlCommand::decode(bytes)? {
            V2xxControlCommand::ReadIdentity64 => {
                self.replies.push_back(vec![b'V'; 64]);
            }
            V2xxControlCommand::SetOutputs { low, .. } => {
                *self.outputs_low.lock().unwrap() = low;
                self.f0_history.lock().unwrap().push(low);
                self.replies.push_back(self.st50());
            }
            _ => {
                self.replies.push_back(self.st50());
            }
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

fn qualified_dust_profile() -> MachineProfile {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../profiles/shopbot-prs-atelier.toml");
    let raw = std::fs::read_to_string(&path).unwrap();
    let mut profile = parse_profile_toml(&raw).unwrap();
    profile.workshop.dust_extraction.wired = true;
    profile.workshop.dust_extraction.output_pin = Some(MeasuredValue::Confirmed { value: 5 });
    profile
}

#[test]
fn m15_action3_dust_activation_sets_only_dust_relay_and_never_revives_spindle_bits() {
    let (wire, wire_out, f0_history) = Wire::new();
    let device = DiscoveredShopBotUsb {
        role: ShopBotUsbRole::V2xxController,
        vendor_id: 0x10C4,
        product_id: 0xEA60,
        serial_number: Some("SB-DUST".to_owned()),
        manufacturer: None,
        product: Some("Mock".to_owned()),
        bus_id: "0".to_owned(),
        device_address: 1,
    };
    let session = LiveV2xxManualSession::connect_with_link(
        HardwareAuthorityLevel::Level7SpindleOutputControl,
        wire,
        DummySpindle,
        device,
    )
    .unwrap();
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let jdir = std::env::temp_dir().join(format!("fabsbp-m15-dust-{nanos}"));
    let mut bridge = LiveManualBridge::from_session(session, jdir.clone()).unwrap();
    bridge
        .set_spindle_outputs_unlocked(true, true)
        .expect("unlock L7");

    // Simulate spindle previously ON on the wire, then turned OFF externally/at job end
    // while stale telemetry might not yet have polled: fresh ST50 has `0x00`.
    let profile = qualified_dust_profile();
    *wire_out.lock().unwrap() = 0x00;

    // Request dust ON (`OUT5 = 0x10`): MUST set strictly `0x10`, NEVER `OUT1 | OUT4` (`0x09`)!
    bridge
        .set_live_dust(true, &profile)
        .expect("qualified dust ON succeeds");
    assert_eq!(*wire_out.lock().unwrap(), 0x10);
    assert_eq!(
        *wire_out.lock().unwrap() & (output_bits::OUT1_SPINDLE | output_bits::OUT4_AUX),
        0,
        "dust activation MUST NEVER set spindle bits OUT1/OUT4"
    );

    // Request dust OFF -> clears strictly `0x10` back to `0x00`.
    bridge.set_live_dust(false, &profile).expect("dust OFF");
    assert_eq!(*wire_out.lock().unwrap(), 0x00);

    // Even if spindle IS currently ON (`0x09`), dust ON sets `0x19` and dust OFF returns strictly `0x09`.
    *wire_out.lock().unwrap() = output_bits::OUT1_SPINDLE | output_bits::OUT4_AUX;
    bridge
        .set_live_dust(true, &profile)
        .expect("dust ON with spindle");
    assert_eq!(*wire_out.lock().unwrap(), 0x19);
    bridge
        .set_live_dust(false, &profile)
        .expect("dust OFF preserves spindle");
    assert_eq!(*wire_out.lock().unwrap(), 0x09);

    assert!(f0_history.lock().unwrap().contains(&0x10));
    drop(bridge);
    let _ = std::fs::remove_dir_all(&jdir);
}
