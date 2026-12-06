//! Daemon-level `M15` (`LEVEL 7`) output isolation tests (`Action 3`).
//!
//! Uses a qualified dust-extraction profile (`wired = true`, `output_pin = Confirmed(5)`) wired
//! through [`LiveManualBridge::from_session`] and a fake V2xx byte link to prove that activating
//! dust extraction sets ONLY its own `OUT5` bit against fresh live `ST50[49]` and NEVER copies
//! or revives a previously active spindle (`OUT1 | OUT4`) bit.

use fabsbp_core::HardwareAuthorityLevel;
use fabsbp_daemon::live_bridge::LiveManualBridge;
use fabsbp_daemon::{
    DaemonRequest, DaemonRequestEnvelope, DaemonResponse, MachineDaemon, IPC_PROTOCOL_VERSION,
};
use fabsbp_profile::{parse_profile_toml, MachineProfile, MeasuredValue};
use fabsbp_protocol::live_manual::{LiveV2xxManualSession, OutputsDisarmState};
use fabsbp_protocol::live_readonly::{DiscoveredShopBotUsb, ShopBotUsbRole, V2xxByteLink};
use fabsbp_protocol::live_spindle::SpindleRpmPort;
use fabsbp_protocol::v2xx::{input_bits, output_bits, V2xxControlCommand, V2XX_FIRMWARE_222};
use fabsbp_protocol::ProtocolError;
use std::collections::VecDeque;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

struct Wire {
    outputs_low: Arc<Mutex<u8>>,
    f0_history: Arc<Mutex<Vec<u8>>>,
    fail_all_f0_zero: Arc<AtomicBool>,
    replies: VecDeque<Vec<u8>>,
}

type WireHandles = (Wire, Arc<Mutex<u8>>, Arc<Mutex<Vec<u8>>>, Arc<AtomicBool>);

impl Wire {
    fn new() -> WireHandles {
        let outputs_low = Arc::new(Mutex::new(0_u8));
        let f0_history = Arc::new(Mutex::new(Vec::new()));
        let fail_all_f0_zero = Arc::new(AtomicBool::new(false));
        (
            Self {
                outputs_low: Arc::clone(&outputs_low),
                f0_history: Arc::clone(&f0_history),
                fail_all_f0_zero: Arc::clone(&fail_all_f0_zero),
                replies: VecDeque::new(),
            },
            outputs_low,
            f0_history,
            fail_all_f0_zero,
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
                self.f0_history.lock().unwrap().push(low);
                if low == 0 && self.fail_all_f0_zero.load(Ordering::SeqCst) {
                    return Err(ProtocolError::Io(
                        "panne USB injectée sur 0xF0 00 00".into(),
                    ));
                }
                *self.outputs_low.lock().unwrap() = low;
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
    let (wire, wire_out, f0_history, _fail_zero) = Wire::new();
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

#[test]
fn m15_p1_daemon_disconnect_preserves_unconfirmed_outputs_disarm_after_session_removal() {
    let (wire, wire_out, f0_history, fail_zero) = Wire::new();
    let device = DiscoveredShopBotUsb {
        role: ShopBotUsbRole::V2xxController,
        vendor_id: 0x10C4,
        product_id: 0xEA60,
        serial_number: Some("SB-DISC".to_owned()),
        manufacturer: None,
        product: Some("Mock".to_owned()),
        bus_id: "0".to_owned(),
        device_address: 2,
    };
    let connect = |wire| {
        LiveV2xxManualSession::connect_with_link(
            HardwareAuthorityLevel::Level7SpindleOutputControl,
            wire,
            DummySpindle,
            device.clone(),
        )
    };
    let session = connect(wire).unwrap();
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let jdir = std::env::temp_dir().join(format!("fabsbp-m15-disc-{nanos}"));
    let mut bridge = LiveManualBridge::from_session(session, jdir.clone()).unwrap();
    bridge
        .set_spindle_outputs_unlocked(true, true)
        .expect("unlock L7");
    let profile = qualified_dust_profile();
    bridge
        .set_live_dust(true, &profile)
        .expect("dust ON sets OUT5");
    assert_eq!(*wire_out.lock().unwrap(), 0x10);

    // Attach to a real `MachineDaemon`, inject total disarm failure, and issue `LiveDisconnect` (`Point 4`).
    let mut daemon = MachineDaemon::new_offline();
    daemon.attach_live_bridge(bridge);
    fail_zero.store(true, Ordering::SeqCst);

    let env = DaemonRequestEnvelope {
        protocol_version: IPC_PROTOCOL_VERSION,
        request_id: 1,
        payload: DaemonRequest::LiveDisconnect,
    };
    let DaemonResponse::Snapshot(snap) = daemon.handle_request(&env).expect("disconnect snapshot")
    else {
        panic!("expected snapshot");
    };
    assert!(!snap.live_mode, "live session removed after disconnect");
    assert_eq!(
        snap.live_outputs_disarm_state,
        OutputsDisarmState::UnconfirmedUnknown,
        "daemon MUST preserve UnconfirmedUnknown after disconnect when final disarm failed!"
    );
    assert!(
        snap.live_last_error
            .as_deref()
            .is_some_and(|m| m.contains("NON CONFIRMÉE")),
        "daemon MUST expose explicit unconfirmed disarm error after disconnect, got: {:?}",
        snap.live_last_error
    );
    assert!(f0_history.lock().unwrap().contains(&0x00));
    // Subsequent snapshots continue reporting UnconfirmedUnknown until a fresh live ST50 confirms OFF.
    let snap2 = daemon.snapshot();
    assert_eq!(
        snap2.live_outputs_disarm_state,
        OutputsDisarmState::UnconfirmedUnknown
    );
    assert_eq!(snap2.live_last_error, snap.live_last_error);

    // A reconnect still reading an active relay fails preflight and leaves the warning latched.
    let (wire, active, _, _) = Wire::new();
    *active.lock().unwrap() = 0x10;
    assert!(matches!(
        connect(wire),
        Err(ProtocolError::PreFlightSafetyBlocked(_))
    ));
    assert_eq!(
        daemon.snapshot().live_outputs_disarm_state,
        OutputsDisarmState::UnconfirmedUnknown
    );

    let (wire, _, _, _) = Wire::new();
    let session = connect(wire).unwrap();
    daemon.attach_live_bridge(LiveManualBridge::from_session(session, jdir.clone()).unwrap());
    let fresh = daemon.snapshot();
    assert!(fresh.live_mode);
    assert_eq!(
        fresh.live_outputs_disarm_state,
        OutputsDisarmState::ConfirmedOff
    );
    assert!(fresh.live_last_error.is_none());
    let DaemonResponse::Snapshot(clean) = daemon.handle_request(&env).unwrap() else {
        panic!("expected disconnect snapshot");
    };
    assert!(!clean.live_mode);
    assert_eq!(
        clean.live_outputs_disarm_state,
        OutputsDisarmState::ConfirmedOff
    );
    assert!(clean.live_last_error.is_none());
    let _ = std::fs::remove_dir_all(&jdir);
}

#[test]
fn m15_p1_daemon_relock_interrupts_active_spindle_job_and_disarms_outputs() {
    use fabsbp_protocol::live_dry_run::{
        LiveDryRunJob, LiveDryRunStep, LiveJobPhase, LEVEL7_SPINDLE_OUTPUT_MASK,
    };
    use fabsbp_protocol::motion_planner::{AxisDynamics, ContourConfig};

    let (wire, wire_out, _f0_history, _fail_zero) = Wire::new();
    let device = DiscoveredShopBotUsb {
        role: ShopBotUsbRole::V2xxController,
        vendor_id: 0x10C4,
        product_id: 0xEA60,
        serial_number: Some("SB-RELOCK".to_owned()),
        manufacturer: None,
        product: Some("Mock".to_owned()),
        bus_id: "0".to_owned(),
        device_address: 3,
    };
    let session = LiveV2xxManualSession::connect_with_link(
        HardwareAuthorityLevel::Level7SpindleOutputControl,
        wire,
        DummySpindle,
        device,
    )
    .unwrap();
    session.set_spindle_outputs_allowed(true);
    let job = LiveDryRunJob {
        run_id: 42,
        source_file: "relock-running.sbp".to_owned(),
        plan_sha256: "relock-running".to_owned(),
        total_plan_events: 2,
        initial_confirmed_events: 0,
        planned_duration_s: 3.0,
        safe_z_machine_steps: 0,
        max_xy_mm_s: 60.0,
        max_z_mm_s: 30.0,
        contour_config: ContourConfig::default(),
        axis_dynamics: AxisDynamics::default(),
        allow_spindle_outputs: true,
        allowed_outputs_mask: LEVEL7_SPINDLE_OUTPUT_MASK,
        spindle_warmup_s: 2,
        min_spindle_rpm: 6_000,
        max_spindle_rpm: 18_000,
        steps: vec![
            LiveDryRunStep::SpindleStart {
                event_index: 0,
                source_line: 1,
            },
            LiveDryRunStep::Dwell {
                event_index: 1,
                source_line: 2,
                duration_s: 2.0,
            },
        ],
    };
    session
        .start_dry_run_job(HardwareAuthorityLevel::Level7SpindleOutputControl, job)
        .unwrap();
    // Wait until spindle warmup is active with OUT = 0x09.
    let deadline = std::time::Instant::now() + Duration::from_secs(2);
    while std::time::Instant::now() < deadline {
        if *wire_out.lock().unwrap() == LEVEL7_SPINDLE_OUTPUT_MASK {
            break;
        }
        std::thread::sleep(Duration::from_millis(15));
    }
    assert_eq!(*wire_out.lock().unwrap(), LEVEL7_SPINDLE_OUTPUT_MASK);

    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let jdir = std::env::temp_dir().join(format!("fabsbp-m15-relock-{nanos}"));
    let mut bridge = LiveManualBridge::from_session(session, jdir.clone()).unwrap();
    // Revoking L7 through the daemon bridge MUST interrupt the running job AND disarm outputs (`Point 3`)!
    bridge
        .set_spindle_outputs_unlocked(false, false)
        .expect("relock L7 interrupts job and confirms OUT=0x00");
    assert_eq!(*wire_out.lock().unwrap(), 0x00);
    let tel = bridge.telemetry();
    assert!(
        matches!(tel.job_phase, LiveJobPhase::Aborted | LiveJobPhase::Faulted),
        "running spindle job MUST be interrupted by L7 relock, got {:?}",
        tel.job_phase
    );
    assert_eq!(tel.outputs_disarm_state, OutputsDisarmState::ConfirmedOff);
    drop(bridge);
    let _ = std::fs::remove_dir_all(&jdir);
}
