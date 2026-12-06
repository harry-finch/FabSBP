//! Offline verification tests for `M15` (`R-019`) Modbus read-only scan, VFD monitoring
//! registers, and spindle start-guard logic (`FakeSpindleModbus`, zero real USB access).

use fabsbp_core::HardwareAuthorityLevel;
use fabsbp_protocol::fake::FakeSpindleModbus;
use fabsbp_protocol::live_readonly::probe_spindle_scan_registers;
use fabsbp_protocol::spindle_modbus::{
    decode_read_holding_outcome, encode_read_holding_register, encode_write_rpm_request,
    evaluate_spindle_start_guard, ModbusReadOutcome, SpindleStartGuardDecision,
    SpindleVfdTelemetry, CANDIDATE_VFD_MONITOR_REGISTERS, SPINDLE_MODBUS_SLAVE,
    SPINDLE_REG_READ_RPM,
};
use fabsbp_protocol::ProtocolError;

#[test]
fn m15_spindle_scan_denies_level0_before_usb() {
    let err = probe_spindle_scan_registers(
        HardwareAuthorityLevel::Level0OfflineOnly,
        CANDIDATE_VFD_MONITOR_REGISTERS,
    )
    .expect_err("LEVEL 0 must be refused before opening USB");
    assert!(matches!(err, ProtocolError::AuthorityDenied { .. }));
}

#[test]
fn m15_fake_spindle_decodes_monitoring_values_and_modbus_exceptions() {
    let mut vfd = FakeSpindleModbus::default();
    vfd.extra_holding_registers.insert(0x2103, 12_000); // hypothetical output speed
    vfd.extra_holding_registers.insert(0x2104, 24); // hypothetical 2.4 A

    // Known confirmed setpoint register 0x0023.
    let req_rpm = encode_read_holding_register(SPINDLE_MODBUS_SLAVE, SPINDLE_REG_READ_RPM);
    let resp_rpm = vfd.exchange(&req_rpm).expect("exchange 0x0023");
    assert_eq!(
        decode_read_holding_outcome(&resp_rpm, SPINDLE_MODBUS_SLAVE).unwrap(),
        ModbusReadOutcome::Value(12_000)
    );

    // Candidate monitoring register 0x2104 (current).
    let req_cur = encode_read_holding_register(SPINDLE_MODBUS_SLAVE, 0x2104);
    let resp_cur = vfd.exchange(&req_cur).expect("exchange 0x2104");
    assert_eq!(
        decode_read_holding_outcome(&resp_cur, SPINDLE_MODBUS_SLAVE).unwrap(),
        ModbusReadOutcome::Value(24)
    );

    // Unsupported register cleanly returns Modbus exception 0x02 (Illegal Data Address).
    let req_unknown = encode_read_holding_register(SPINDLE_MODBUS_SLAVE, 0x210F);
    let resp_unknown = vfd.exchange(&req_unknown).expect("exchange 0x210F");
    assert_eq!(
        decode_read_holding_outcome(&resp_unknown, SPINDLE_MODBUS_SLAVE).unwrap(),
        ModbusReadOutcome::Exception(0x02)
    );
}

#[test]
fn m15_start_guard_detects_spindle_key_off_vfd_fault_and_rpm_mismatch() {
    let mut vfd = FakeSpindleModbus::default();
    let write_req = encode_write_rpm_request(SPINDLE_MODBUS_SLAVE, 14_000);
    let _ = vfd.exchange(&write_req).unwrap();

    // 1. Nominal start: key armed, OUT1 active, speed & current measured.
    let ok_tel = vfd.sample_telemetry(true);
    assert_eq!(ok_tel.actual_rpm_measured, Some(14_000));
    assert!(ok_tel.output_current_amps.unwrap() > 0.0);
    assert_eq!(
        evaluate_spindle_start_guard(14_000, 6_000, 18_000, 200, &ok_tel),
        SpindleStartGuardDecision::AllowMotion
    );

    // 2. Spindle safety key forgotten on OFF -> OUT1 commanded but actual RPM stays 0 -> BLOCK motion!
    vfd.spindle_key_armed = false;
    let key_off_tel = vfd.sample_telemetry(true);
    assert_eq!(key_off_tel.actual_rpm_measured, Some(0));
    match evaluate_spindle_start_guard(14_000, 6_000, 18_000, 200, &key_off_tel) {
        SpindleStartGuardDecision::BlockMotion { reason } => {
            assert!(
                reason.contains("clé"),
                "expected key-off guidance, got: {reason}"
            );
        }
        SpindleStartGuardDecision::AllowMotion => panic!("must block motion when spindle is 0 RPM"),
    }

    // 3. VFD fault active -> BLOCK motion!
    vfd.spindle_key_armed = true;
    vfd.fault_code = 0x0007;
    let fault_tel = vfd.sample_telemetry(true);
    assert!(matches!(
        evaluate_spindle_start_guard(14_000, 6_000, 18_000, 200, &fault_tel),
        SpindleStartGuardDecision::BlockMotion { .. }
    ));

    // 4. Missing COM7 readback -> BLOCK motion!
    assert!(matches!(
        evaluate_spindle_start_guard(14_000, 6_000, 18_000, 200, &SpindleVfdTelemetry::default()),
        SpindleStartGuardDecision::BlockMotion { .. }
    ));

    // 5. Out-of-profile RPM request -> BLOCK motion!
    vfd.fault_code = 0;
    let nominal = vfd.sample_telemetry(true);
    assert!(matches!(
        evaluate_spindle_start_guard(24_000, 6_000, 18_000, 200, &nominal),
        SpindleStartGuardDecision::BlockMotion { .. }
    ));
}

#[test]
fn m15_live_spindle_write_denies_level6_and_out_of_range_before_usb() {
    let err_auth = fabsbp_protocol::live_spindle::set_and_verify_spindle_rpm(
        HardwareAuthorityLevel::Level6AutomatedNonCuttingJob,
        12_000,
        6_000,
        18_000,
    )
    .expect_err("LEVEL 6 must never write COM7 RPM");
    assert!(matches!(err_auth, ProtocolError::AuthorityDenied { .. }));

    let err_range = fabsbp_protocol::live_spindle::set_and_verify_spindle_rpm(
        HardwareAuthorityLevel::Level7SpindleOutputControl,
        25_000,
        6_000,
        18_000,
    )
    .expect_err("out-of-range RPM must fail before opening USB");
    assert!(matches!(
        err_range,
        ProtocolError::PreFlightSafetyBlocked(_)
    ));
}

// ---------------------------------------------------------------------------
// Real worker + `execute_dry_run_job` integration harness over fake V2xx wire
// (`AUD-001`, `AUD-002`, `AUD-003`, `AUD-005`)
// ---------------------------------------------------------------------------

use fabsbp_protocol::live_dry_run::{
    LiveDryRunJob, LiveDryRunStep, LiveJobEvent, LiveJobPhase, LEVEL7_SPINDLE_OUTPUT_MASK,
};
use fabsbp_protocol::live_manual::{LiveV2xxManualSession, OutputsDisarmState};
use fabsbp_protocol::live_readonly::{DiscoveredShopBotUsb, ShopBotUsbRole, V2xxByteLink};
use fabsbp_protocol::live_spindle::SpindleRpmPort;
use fabsbp_protocol::motion_planner::{AxisDynamics, ContourConfig};
use fabsbp_protocol::v2xx::{
    decode_step_stream, input_bits, output_bits, verify_motion_block, V2xxControlCommand,
    V2XX_FIRMWARE_222,
};
use std::collections::VecDeque;
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

#[allow(clippy::struct_excessive_bools)]
#[derive(Default)]
struct WireState {
    outputs_low: u8,
    inputs_low: u8,
    axis_steps: [i32; 3],
    stream_buf: Vec<u8>,
    reply_queue: VecDeque<Vec<u8>>,
    f0_history: Vec<u8>,
    fail_next_f9: bool,
    fail_all_f0_zero: bool,
    stuck_outputs: u8,
    fail_next_poll: bool,
    /// When true, applies non-zero `0xF0` to `outputs_low` (controller turns ON!) then drops the 50 B reply (`Point 1`).
    drop_next_f0_nonzero_reply: bool,
    /// Delay (ms) before delivering the reply of a non-zero `0xF0` write (`Point 2`).
    f0_nonzero_reply_delay_ms: u64,
    /// Optional hook triggered when `PollStatus` runs after `COM7` (`Point 3`).
    on_poll_hook: Option<Box<dyn FnMut(usize) + Send>>,
    drop_outputs_on_next_f9: bool,
    trigger_in4_on_poll_count: Option<usize>,
    poll_count: usize,
}

impl WireState {
    fn encode_st50(&self) -> Vec<u8> {
        let mut buf = vec![0_u8; 50];
        buf[0] = V2XX_FIRMWARE_222;
        buf[1] = self.inputs_low;
        buf[18..22].copy_from_slice(&self.axis_steps[0].to_be_bytes());
        buf[22..26].copy_from_slice(&self.axis_steps[1].to_be_bytes());
        buf[26..30].copy_from_slice(&self.axis_steps[2].to_be_bytes());
        buf[49] = self.outputs_low;
        buf
    }

    fn encode_ack6(&self) -> Vec<u8> {
        vec![0x00, 0x07, self.inputs_low, 0x00, 0x00, 0x00]
    }
}

struct MockV2xxWire {
    state: Arc<Mutex<WireState>>,
}

impl MockV2xxWire {
    fn new() -> (Self, Arc<Mutex<WireState>>) {
        let state = Arc::new(Mutex::new(WireState {
            inputs_low: input_bits::IN1_Z_PLATE, // IN1=1 (plate not touching)
            ..WireState::default()
        }));
        (
            Self {
                state: Arc::clone(&state),
            },
            state,
        )
    }
}

impl V2xxByteLink for MockV2xxWire {
    fn bulk_write(&mut self, bytes: &[u8]) -> Result<(), ProtocolError> {
        let mut st = self.state.lock().unwrap();
        if bytes.len() == 6 {
            match V2xxControlCommand::decode(bytes)? {
                V2xxControlCommand::ReadIdentity64 => {
                    let mut id = vec![b' '; 64];
                    let txt = b"ShopBot V2xx Mock";
                    id[..txt.len()].copy_from_slice(txt);
                    st.reply_queue.push_back(id);
                }
                V2xxControlCommand::PollStatus => {
                    st.poll_count += 1;
                    let count = st.poll_count;
                    if let Some(mut hook) = st.on_poll_hook.take() {
                        drop(st);
                        hook(count);
                        st = self.state.lock().unwrap();
                        st.on_poll_hook = Some(hook);
                    }
                    if st.fail_next_poll {
                        st.fail_next_poll = false;
                        return Err(ProtocolError::Io("erreur lecture 0xE0 injectée".into()));
                    }
                    if let Some(n) = st.trigger_in4_on_poll_count {
                        if st.poll_count >= n {
                            st.inputs_low |= input_bits::IN4_STOP;
                        }
                    }
                    let frame = st.encode_st50();
                    st.reply_queue.push_back(frame);
                }
                V2xxControlCommand::SetOutputs { low, .. } => {
                    st.f0_history.push(low);
                    if low == 0 && st.fail_all_f0_zero {
                        return Err(ProtocolError::Io(
                            "panne USB injectée sur 0xF0 00 00".into(),
                        ));
                    }
                    st.outputs_low = low | st.stuck_outputs;
                    if low != 0 && st.drop_next_f0_nonzero_reply {
                        st.drop_next_f0_nonzero_reply = false;
                        // Controller applied `low`, but reply frame is dropped (`Point 1`)!
                        return Ok(());
                    }
                    let delay_ms = if low != 0 {
                        st.f0_nonzero_reply_delay_ms
                    } else {
                        0
                    };
                    let frame = st.encode_st50();
                    if delay_ms > 0 {
                        drop(st);
                        std::thread::sleep(Duration::from_millis(delay_ms));
                        self.state.lock().unwrap().reply_queue.push_back(frame);
                    } else {
                        st.reply_queue.push_back(frame);
                    }
                }
                V2xxControlCommand::SetStreamBlockSize { .. } => {
                    if st.fail_next_f9 {
                        st.fail_next_f9 = false;
                        return Err(ProtocolError::PreFlightSafetyBlocked(
                            "défaut injecté sur 0xF9 après activation broche".into(),
                        ));
                    }
                    if st.drop_outputs_on_next_f9 {
                        st.drop_outputs_on_next_f9 = false;
                        st.outputs_low = 0;
                    }
                    st.stream_buf.clear();
                    let frame = st.encode_st50();
                    st.reply_queue.push_back(frame);
                }
                V2xxControlCommand::Raw6(_) | V2xxControlCommand::WriteAxisPositions(_) => {
                    let frame = st.encode_st50();
                    st.reply_queue.push_back(frame);
                }
            }
            return Ok(());
        }
        if bytes.len() == 192 {
            let payload = verify_motion_block(bytes)?;
            st.stream_buf.extend_from_slice(payload);
            let ack = st.encode_ack6();
            st.reply_queue.push_back(ack);
            if let Ok(decoded) = decode_step_stream(&st.stream_buf) {
                if decoded.ended_cleanly {
                    for ax in 0..3 {
                        st.axis_steps[ax] += decoded.delta_steps[ax];
                    }
                    st.stream_buf.clear();
                    let complete = st.encode_st50();
                    st.reply_queue.push_back(complete);
                }
            }
            return Ok(());
        }
        Err(ProtocolError::Io(format!(
            "trame inattendue {} B",
            bytes.len()
        )))
    }

    fn bulk_read_exact(
        &mut self,
        expected_len: usize,
        _timeout: Duration,
    ) -> Result<Vec<u8>, ProtocolError> {
        let mut st = self.state.lock().unwrap();
        let next = st
            .reply_queue
            .pop_front()
            .ok_or_else(|| ProtocolError::Io(format!("aucune réponse prête ({expected_len} B)")))?;
        assert_eq!(next.len(), expected_len, "mismatch reply len");
        Ok(next)
    }

    fn vendor_out(&mut self, _request: u8, _value: u16, _data: &[u8]) -> Result<(), ProtocolError> {
        Ok(())
    }
}

struct MockSpindlePort {
    rpm: u16,
    read_delay_ms: u64,
    on_read_started: Option<mpsc::Sender<()>>,
}

impl MockSpindlePort {
    fn new(rpm: u16) -> Self {
        Self {
            rpm,
            read_delay_ms: 0,
            on_read_started: None,
        }
    }
}

impl SpindleRpmPort for MockSpindlePort {
    fn set_and_verify_rpm(
        &mut self,
        authority: HardwareAuthorityLevel,
        target_rpm: u16,
        min_rpm: u16,
        max_rpm: u16,
    ) -> Result<u16, ProtocolError> {
        fabsbp_protocol::ensure_authority(
            authority,
            HardwareAuthorityLevel::Level7SpindleOutputControl,
        )?;
        self.rpm = target_rpm;
        fabsbp_protocol::live_spindle::verify_spindle_start_guard_from_readback(
            target_rpm, min_rpm, max_rpm, None, None,
        )
    }

    fn read_and_verify_rpm(
        &mut self,
        _authority: HardwareAuthorityLevel,
        min_rpm: u16,
        max_rpm: u16,
    ) -> Result<u16, ProtocolError> {
        if let Some(ref tx) = self.on_read_started {
            let _ = tx.send(());
        }
        if self.read_delay_ms > 0 {
            std::thread::sleep(Duration::from_millis(self.read_delay_ms));
        }
        fabsbp_protocol::live_spindle::verify_spindle_start_guard_from_readback(
            self.rpm, min_rpm, max_rpm, None, None,
        )
    }
}

fn mock_device() -> DiscoveredShopBotUsb {
    DiscoveredShopBotUsb {
        role: ShopBotUsbRole::V2xxController,
        vendor_id: 0x10C4,
        product_id: 0xEA60,
        serial_number: Some("SB-MOCK".to_owned()),
        product: Some("Mock V2xx".to_owned()),
        manufacturer: None,
        bus_id: "0".to_owned(),
        device_address: 1,
    }
}

fn wait_for_phase(session: &LiveV2xxManualSession, target: &[LiveJobPhase]) -> LiveJobPhase {
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        let phase = session.telemetry().job_phase;
        if target.contains(&phase) {
            return phase;
        }
        std::thread::sleep(Duration::from_millis(15));
    }
    session.telemetry().job_phase
}

fn sample_spindle_job(allow_spindle: bool) -> LiveDryRunJob {
    let steps = if allow_spindle {
        vec![
            LiveDryRunStep::SpindleSetSpeed {
                event_index: 0,
                source_line: 1,
                rpm: 14_000,
            },
            LiveDryRunStep::SpindleStart {
                event_index: 1,
                source_line: 2,
            },
            LiveDryRunStep::Linear {
                event_index: 2,
                source_line: 3,
                target_steps: [100, 0, 0],
                feed_mm_s: 20.0,
                is_rapid: false,
            },
            LiveDryRunStep::SpindleStop {
                event_index: 3,
                source_line: 4,
            },
        ]
    } else {
        vec![
            LiveDryRunStep::InhibitedOutput {
                event_index: 0,
                source_line: 1,
                label: "TR,14000".to_owned(),
            },
            LiveDryRunStep::InhibitedOutput {
                event_index: 1,
                source_line: 2,
                label: "C6".to_owned(),
            },
            LiveDryRunStep::Linear {
                event_index: 2,
                source_line: 3,
                target_steps: [100, 0, 0],
                feed_mm_s: 20.0,
                is_rapid: false,
            },
            LiveDryRunStep::InhibitedOutput {
                event_index: 3,
                source_line: 4,
                label: "C7".to_owned(),
            },
        ]
    };
    LiveDryRunJob {
        run_id: 1,
        source_file: "trophee-mini.sbp".to_owned(),
        plan_sha256: "abc".to_owned(),
        total_plan_events: 4,
        initial_confirmed_events: 0,
        planned_duration_s: 1.0,
        safe_z_machine_steps: 500,
        max_xy_mm_s: 60.0,
        max_z_mm_s: 30.0,
        contour_config: ContourConfig::default(),
        axis_dynamics: AxisDynamics::default(),
        allow_spindle_outputs: allow_spindle,
        allowed_outputs_mask: if allow_spindle {
            LEVEL7_SPINDLE_OUTPUT_MASK
        } else {
            0
        },
        spindle_warmup_s: 0,
        min_spindle_rpm: 6_000,
        max_spindle_rpm: 18_000,
        steps,
    }
}

#[test]
#[allow(clippy::too_many_lines)]
fn m15_aud001_worker_runs_l6_and_l7_spindle_job_and_disarms_on_fault() {
    // 1. LEVEL 6 dry-run: zero 0xF0 commands emitted, completes cleanly.
    let (wire_l6, st_l6) = MockV2xxWire::new();
    let sess_l6 = LiveV2xxManualSession::connect_with_link(
        HardwareAuthorityLevel::Level6AutomatedNonCuttingJob,
        wire_l6,
        MockSpindlePort::new(12_000),
        mock_device(),
    )
    .unwrap();
    sess_l6
        .start_dry_run_job(
            HardwareAuthorityLevel::Level6AutomatedNonCuttingJob,
            sample_spindle_job(false),
        )
        .unwrap();
    assert_eq!(
        wait_for_phase(&sess_l6, &[LiveJobPhase::Completed, LiveJobPhase::Faulted]),
        LiveJobPhase::Completed
    );
    assert!(st_l6.lock().unwrap().f0_history.is_empty());
    assert_eq!(sess_l6.telemetry().axis_steps, [100, 0, 0]);
    sess_l6.disconnect();

    // 2. LEVEL 7 nominal (TR + C6 + Linear + C7): MUST pass prepare_stream_192 with OUT=0x09 and finish with OUT=0x00!
    let (wire_l7, st_l7) = MockV2xxWire::new();
    let sess_l7 = LiveV2xxManualSession::connect_with_link(
        HardwareAuthorityLevel::Level7SpindleOutputControl,
        wire_l7,
        MockSpindlePort::new(12_000),
        mock_device(),
    )
    .unwrap();
    sess_l7.set_spindle_outputs_allowed(true);
    sess_l7
        .start_dry_run_job(
            HardwareAuthorityLevel::Level7SpindleOutputControl,
            sample_spindle_job(true),
        )
        .unwrap();
    assert_eq!(
        wait_for_phase(&sess_l7, &[LiveJobPhase::Completed, LiveJobPhase::Faulted]),
        LiveJobPhase::Completed,
        "L7 job must succeed after spindle start (err={:?})",
        sess_l7.telemetry().last_error
    );
    let tel7 = sess_l7.telemetry();
    assert_eq!(tel7.axis_steps, [100, 0, 0]);
    assert_eq!(tel7.spindle_rpm_confirmed, Some(14_000));
    assert_eq!(tel7.outputs_low, 0);
    assert_eq!(tel7.outputs_disarm_state, OutputsDisarmState::ConfirmedOff);
    assert_eq!(st_l7.lock().unwrap().f0_history, vec![0x09, 0x00, 0x00]);
    sess_l7.disconnect();

    // 3. Fault right after OUT1|OUT4 activation: worker MUST automatically send `0xF0 00 00`!
    let (wire_fault, st_fault) = MockV2xxWire::new();
    st_fault.lock().unwrap().fail_next_f9 = true;
    let sess_fault = LiveV2xxManualSession::connect_with_link(
        HardwareAuthorityLevel::Level7SpindleOutputControl,
        wire_fault,
        MockSpindlePort::new(12_000),
        mock_device(),
    )
    .unwrap();
    sess_fault.set_spindle_outputs_allowed(true);
    sess_fault
        .start_dry_run_job(
            HardwareAuthorityLevel::Level7SpindleOutputControl,
            sample_spindle_job(true),
        )
        .unwrap();
    assert_eq!(
        wait_for_phase(
            &sess_fault,
            &[LiveJobPhase::Completed, LiveJobPhase::Faulted]
        ),
        LiveJobPhase::Faulted
    );
    assert_eq!(st_fault.lock().unwrap().outputs_low, 0);
    assert_eq!(st_fault.lock().unwrap().f0_history, vec![0x09, 0x00]);
    assert_eq!(
        sess_fault.telemetry().outputs_disarm_state,
        OutputsDisarmState::ConfirmedOff
    );
    sess_fault.disconnect();

    // 4. Fault AND disarm fails -> telemetry MUST expose `OutputsDisarmState::UnconfirmedUnknown`!
    let (wire_unc, st_unc) = MockV2xxWire::new();
    {
        let mut g = st_unc.lock().unwrap();
        g.fail_next_f9 = true;
        g.fail_all_f0_zero = true;
    }
    let sess_unc = LiveV2xxManualSession::connect_with_link(
        HardwareAuthorityLevel::Level7SpindleOutputControl,
        wire_unc,
        MockSpindlePort::new(12_000),
        mock_device(),
    )
    .unwrap();
    sess_unc.set_spindle_outputs_allowed(true);
    sess_unc
        .start_dry_run_job(
            HardwareAuthorityLevel::Level7SpindleOutputControl,
            sample_spindle_job(true),
        )
        .unwrap();
    assert_eq!(
        wait_for_phase(&sess_unc, &[LiveJobPhase::Faulted]),
        LiveJobPhase::Faulted
    );
    assert_eq!(
        sess_unc.telemetry().outputs_disarm_state,
        OutputsDisarmState::UnconfirmedUnknown
    );
    assert!(sess_unc
        .telemetry()
        .last_error
        .as_deref()
        .is_some_and(|m| m.contains("COUPURE SORTIES NON CONFIRMÉE")));
    sess_unc.disconnect();
}

#[test]
fn m15_aud002_idle_stop_disarms_spindle_partial_clear_preserves_dust_and_dwell_detects_in4() {
    let (wire, st) = MockV2xxWire::new();
    let sess = LiveV2xxManualSession::connect_with_link(
        HardwareAuthorityLevel::Level7SpindleOutputControl,
        wire,
        MockSpindlePort::new(14_000),
        mock_device(),
    )
    .unwrap();
    sess.set_spindle_outputs_allowed(true);

    // 1. Activate spindle (OUT1|OUT4 = 0x09) + dust (OUT5 = 0x10) = 0x19.
    let mask_spindle = output_bits::OUT1_SPINDLE | output_bits::OUT4_AUX;
    let mask_dust = 1_u8 << 4; // OUT5
    assert_eq!(
        sess.set_outputs(
            HardwareAuthorityLevel::Level7SpindleOutputControl,
            mask_spindle | mask_dust,
            0
        )
        .unwrap(),
        0x19
    );

    // 2. Partial clear of spindle ONLY (`clear_output_bits`) succeeds AND preserves OUT5 dust!
    assert_eq!(sess.clear_output_bits(mask_spindle, 0).unwrap(), mask_dust);
    assert_eq!(st.lock().unwrap().outputs_low, mask_dust);

    // 3. Re-enable spindle, then fire general Stop while IDLE -> MUST cut ALL outputs to 0x00!
    assert_eq!(
        sess.set_outputs(
            HardwareAuthorityLevel::Level7SpindleOutputControl,
            mask_spindle | mask_dust,
            0
        )
        .unwrap(),
        0x19
    );
    sess.stop_handle().trigger_stop();
    let deadline = Instant::now() + Duration::from_secs(2);
    while Instant::now() < deadline && st.lock().unwrap().outputs_low != 0 {
        std::thread::sleep(Duration::from_millis(15));
    }
    assert_eq!(
        st.lock().unwrap().outputs_low,
        0,
        "general Stop at idle MUST cut manual spindle + outputs"
    );
    assert_eq!(
        sess.telemetry().outputs_disarm_state,
        OutputsDisarmState::ConfirmedOff
    );

    // 4. IN4 triggered during a 2-second Dwell MUST abort quickly instead of sleeping through!
    {
        let mut g = st.lock().unwrap();
        g.trigger_in4_on_poll_count = Some(g.poll_count + 2);
    }
    let dwell_job = LiveDryRunJob {
        run_id: 2,
        source_file: "dwell.sbp".to_owned(),
        plan_sha256: "dwell".to_owned(),
        total_plan_events: 1,
        initial_confirmed_events: 0,
        planned_duration_s: 2.0,
        safe_z_machine_steps: 500,
        max_xy_mm_s: 60.0,
        max_z_mm_s: 30.0,
        contour_config: ContourConfig::default(),
        axis_dynamics: AxisDynamics::default(),
        allow_spindle_outputs: false,
        allowed_outputs_mask: 0,
        spindle_warmup_s: 0,
        min_spindle_rpm: 6_000,
        max_spindle_rpm: 18_000,
        steps: vec![LiveDryRunStep::Dwell {
            event_index: 0,
            source_line: 1,
            duration_s: 3.0,
        }],
    };
    let t0 = Instant::now();
    sess.start_dry_run_job(
        HardwareAuthorityLevel::Level6AutomatedNonCuttingJob,
        dwell_job,
    )
    .unwrap();
    assert_eq!(
        wait_for_phase(&sess, &[LiveJobPhase::Faulted, LiveJobPhase::Completed]),
        LiveJobPhase::Faulted
    );
    assert!(
        t0.elapsed() < Duration::from_millis(1500),
        "IN4 during dwell must abort promptly, took {:?}",
        t0.elapsed()
    );
    sess.disconnect();
}

#[test]
fn m15_aud003_relock_blocks_late_activation_and_reports_unconfirmed_disarm() {
    let (wire, st) = MockV2xxWire::new();
    let sess = LiveV2xxManualSession::connect_with_link(
        HardwareAuthorityLevel::Level7SpindleOutputControl,
        wire,
        MockSpindlePort::new(14_000),
        mock_device(),
    )
    .unwrap();
    sess.set_spindle_outputs_allowed(true);
    assert_eq!(
        sess.set_outputs(
            HardwareAuthorityLevel::Level7SpindleOutputControl,
            LEVEL7_SPINDLE_OUTPUT_MASK,
            0
        )
        .unwrap(),
        LEVEL7_SPINDLE_OUTPUT_MASK
    );

    // Revoke L7 -> any subsequent activation is refused immediately.
    sess.set_spindle_outputs_allowed(false);
    assert!(sess
        .set_outputs(
            HardwareAuthorityLevel::Level7SpindleOutputControl,
            LEVEL7_SPINDLE_OUTPUT_MASK | (1 << 4),
            0
        )
        .is_err());

    // Simulate failed `0xF0 00 00` during re-lock -> MUST return Err AND mark `UnconfirmedUnknown`!
    st.lock().unwrap().fail_all_f0_zero = true;
    assert!(sess.clear_all_outputs().is_err());
    assert_eq!(
        sess.telemetry().outputs_disarm_state,
        OutputsDisarmState::UnconfirmedUnknown
    );
    sess.disconnect();
}

#[test]
fn m15_aud005_reentry_moves_never_advance_sbp_event_confirmed_on_interruption() {
    let (wire, st) = MockV2xxWire::new();
    let sess = LiveV2xxManualSession::connect_with_link(
        HardwareAuthorityLevel::Level6AutomatedNonCuttingJob,
        wire,
        MockSpindlePort::new(12_000),
        mock_device(),
    )
    .unwrap();

    // Recovery job starting from event 9: 3 ReentryMoves, then real SBP event_index 9.
    // Inject a fault on the 4th stream (i.e. right AFTER all 3 ReentryMoves completed, BEFORE event 9 runs!).
    let job = LiveDryRunJob {
        run_id: 42,
        source_file: "reprise.sbp".to_owned(),
        plan_sha256: "reprise".to_owned(),
        total_plan_events: 12,
        initial_confirmed_events: 9,
        planned_duration_s: 1.0,
        safe_z_machine_steps: 500,
        max_xy_mm_s: 60.0,
        max_z_mm_s: 30.0,
        contour_config: ContourConfig::default(),
        axis_dynamics: AxisDynamics::default(),
        allow_spindle_outputs: false,
        allowed_outputs_mask: 0,
        spindle_warmup_s: 0,
        min_spindle_rpm: 6_000,
        max_spindle_rpm: 18_000,
        steps: vec![
            LiveDryRunStep::ReentryMove {
                stage: "retract_safe_z".to_owned(),
                target_steps: [0, 0, 500],
                feed_mm_s: 15.0,
            },
            LiveDryRunStep::ReentryMove {
                stage: "position_xy_at_safe_z".to_owned(),
                target_steps: [200, 100, 500],
                feed_mm_s: 25.0,
            },
            LiveDryRunStep::ReentryMove {
                stage: "plunge_to_entry_z".to_owned(),
                target_steps: [200, 100, 100],
                feed_mm_s: 12.0,
            },
            // Programmed Dwell followed by first remaining SBP move (event_index 9).
            // Trigger IN4 during the dwell right after re-entry completes.
            LiveDryRunStep::Dwell {
                event_index: 9,
                source_line: 10,
                duration_s: 2.0,
            },
        ],
    };

    let (ev_tx, ev_rx) = mpsc::channel();
    let token = sess
        .reserve_dry_run_job(HardwareAuthorityLevel::Level6AutomatedNonCuttingJob)
        .unwrap();
    // Arm IN4 after the 3 re-entry moves' polls so it fires during the dwell before event 9 finishes.
    {
        let mut g = st.lock().unwrap();
        g.trigger_in4_on_poll_count = Some(g.poll_count + 5);
    }
    sess.launch_reserved_dry_run_job(token, job, Some(ev_tx))
        .unwrap();
    assert_eq!(
        wait_for_phase(&sess, &[LiveJobPhase::Faulted, LiveJobPhase::Completed]),
        LiveJobPhase::Faulted
    );

    let events: Vec<LiveJobEvent> = ev_rx.try_iter().collect();
    let reentry_stages: Vec<&str> = events
        .iter()
        .filter_map(|e| match e {
            LiveJobEvent::RecoveryReentryStepCompleted { stage, .. } => Some(stage.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(
        reentry_stages,
        vec![
            "retract_safe_z",
            "position_xy_at_safe_z",
            "plunge_to_entry_z"
        ]
    );
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, LiveJobEvent::EventConfirmed { .. })),
        "preparatory ReentryMoves MUST NEVER emit EventConfirmed! got: {events:?}"
    );
    assert_eq!(sess.telemetry().job_confirmed_events, 9);
    sess.disconnect();
}

#[test]
fn m15_action1_stop_during_com7_read_emits_zero_spindle_on() {
    let (wire, st) = MockV2xxWire::new();
    let (read_started_tx, read_started_rx) = mpsc::channel();
    let spindle = MockSpindlePort {
        rpm: 14_000,
        read_delay_ms: 180,
        on_read_started: Some(read_started_tx),
    };
    let sess = LiveV2xxManualSession::connect_with_link(
        HardwareAuthorityLevel::Level7SpindleOutputControl,
        wire,
        spindle,
        mock_device(),
    )
    .unwrap();
    sess.set_spindle_outputs_allowed(true);

    // Start L7 job; fire Stop WHILE `COM7` read_and_verify_rpm is in flight!
    sess.start_dry_run_job(
        HardwareAuthorityLevel::Level7SpindleOutputControl,
        sample_spindle_job(true),
    )
    .unwrap();
    read_started_rx
        .recv_timeout(Duration::from_secs(2))
        .expect("COM7 read started");
    sess.stop_handle().trigger_stop();

    assert_eq!(
        wait_for_phase(&sess, &[LiveJobPhase::Aborted, LiveJobPhase::Faulted]),
        LiveJobPhase::Aborted
    );
    let hist = st.lock().unwrap().f0_history.clone();
    assert!(
        hist.iter().all(|&b| b == 0),
        "ZERO spindle ON (`0x09`) may be emitted after Stop during COM7 read! f0_history={hist:?}"
    );
    // Also verify manual `set_output_bits` captured with a pre-Stop epoch is rejected without writing 0xF0!
    let epoch_before = sess.stop_epoch();
    sess.stop_handle().trigger_stop();
    assert!(sess
        .set_output_bits(
            HardwareAuthorityLevel::Level7SpindleOutputControl,
            LEVEL7_SPINDLE_OUTPUT_MASK,
            0,
            Some(epoch_before),
        )
        .is_err());
    assert!(st.lock().unwrap().f0_history.iter().all(|&b| b == 0));
    sess.disconnect();
}

#[test]
fn m15_action2_expired_output_activation_never_executes_after_job() {
    let (wire, st) = MockV2xxWire::new();
    let sess = LiveV2xxManualSession::connect_with_link(
        HardwareAuthorityLevel::Level7SpindleOutputControl,
        wire,
        MockSpindlePort::new(14_000),
        mock_device(),
    )
    .unwrap();
    sess.set_spindle_outputs_allowed(true);

    // Start a 350 ms dwell job that occupies the single worker thread.
    let job = LiveDryRunJob {
        run_id: 10,
        source_file: "busy.sbp".to_owned(),
        plan_sha256: "busy".to_owned(),
        total_plan_events: 1,
        initial_confirmed_events: 0,
        planned_duration_s: 0.35,
        safe_z_machine_steps: 500,
        max_xy_mm_s: 60.0,
        max_z_mm_s: 30.0,
        contour_config: ContourConfig::default(),
        axis_dynamics: AxisDynamics::default(),
        allow_spindle_outputs: false,
        allowed_outputs_mask: 0,
        spindle_warmup_s: 0,
        min_spindle_rpm: 6_000,
        max_spindle_rpm: 18_000,
        steps: vec![LiveDryRunStep::Dwell {
            event_index: 0,
            source_line: 1,
            duration_s: 0.35,
        }],
    };
    sess.start_dry_run_job(HardwareAuthorityLevel::Level6AutomatedNonCuttingJob, job)
        .unwrap();
    std::thread::sleep(Duration::from_millis(30));

    // Queue an output activation with a short 60 ms timeout while worker is busy -> expires!
    let err = sess
        .set_output_bits_with_timeout(
            HardwareAuthorityLevel::Level7SpindleOutputControl,
            1 << 4, // OUT5 dust
            0,
            None,
            Duration::from_millis(60),
        )
        .expect_err("must time out while worker runs job");
    assert!(err.to_string().contains("délai dépassé"));

    // Wait for job completion + extra idle ticks -> expired request MUST NEVER activate OUT5!
    assert_eq!(
        wait_for_phase(&sess, &[LiveJobPhase::Completed, LiveJobPhase::Faulted]),
        LiveJobPhase::Completed
    );
    std::thread::sleep(Duration::from_millis(120));
    assert_eq!(st.lock().unwrap().outputs_low, 0);
    assert!(
        st.lock().unwrap().f0_history.is_empty(),
        "expired output activation MUST NEVER emit 0xF0 after job ends"
    );
    sess.disconnect();
}

#[test]
#[allow(clippy::too_many_lines)]
fn m15_action4_spindle_output_drop_before_cut_faults_while_spindle_off_move_allowed() {
    let (wire, st) = MockV2xxWire::new();
    let sess = LiveV2xxManualSession::connect_with_link(
        HardwareAuthorityLevel::Level7SpindleOutputControl,
        wire,
        MockSpindlePort::new(14_000),
        mock_device(),
    )
    .unwrap();
    sess.set_spindle_outputs_allowed(true);

    // Job with: 1) legitimate rapid BEFORE spindle start (OUT == 0x00 OK), 2) SpindleStart (0x09),
    // 3) cut move — simulate controller dropping OUT back to 0x00 right before the cut's 0xF9!
    let job = LiveDryRunJob {
        run_id: 20,
        source_file: "drop-out.sbp".to_owned(),
        plan_sha256: "drop".to_owned(),
        total_plan_events: 4,
        initial_confirmed_events: 0,
        planned_duration_s: 1.0,
        safe_z_machine_steps: 500,
        max_xy_mm_s: 60.0,
        max_z_mm_s: 30.0,
        contour_config: ContourConfig::default(),
        axis_dynamics: AxisDynamics::default(),
        allow_spindle_outputs: true,
        allowed_outputs_mask: LEVEL7_SPINDLE_OUTPUT_MASK,
        spindle_warmup_s: 0,
        min_spindle_rpm: 6_000,
        max_spindle_rpm: 18_000,
        steps: vec![
            LiveDryRunStep::Linear {
                event_index: 0,
                source_line: 1,
                target_steps: [0, 0, 50],
                feed_mm_s: 20.0,
                is_rapid: true,
            },
            LiveDryRunStep::SpindleStart {
                event_index: 1,
                source_line: 2,
            },
            LiveDryRunStep::Linear {
                event_index: 2,
                source_line: 3,
                target_steps: [100, 0, 50],
                feed_mm_s: 20.0,
                is_rapid: false,
            },
            LiveDryRunStep::SpindleStop {
                event_index: 3,
                source_line: 4,
            },
        ],
    };

    // Wait until after the initial spindle-off rapid by dropping outputs on the 2nd 0xF9?
    // Even simpler: test both! First verify spindle-off rapid works with drop disabled,
    // OR here drop outputs right before the cut move via a job starting with SpindleStart!
    let mut job_cut = job.clone();
    job_cut.steps.remove(0); // SpindleStart -> Linear(100, 0, 50) -> SpindleStop
    st.lock().unwrap().drop_outputs_on_next_f9 = true;

    sess.start_dry_run_job(HardwareAuthorityLevel::Level7SpindleOutputControl, job_cut)
        .unwrap();
    assert_eq!(
        wait_for_phase(&sess, &[LiveJobPhase::Completed, LiveJobPhase::Faulted]),
        LiveJobPhase::Faulted,
        "lost spindle output before cut MUST fault, never move!"
    );
    assert_eq!(
        st.lock().unwrap().axis_steps,
        [0, 0, 0],
        "zero cutting steps may be executed when spindle outputs dropped"
    );
    assert!(sess
        .telemetry()
        .last_error
        .as_deref()
        .is_some_and(|m| m.contains("perte des sorties broche")));
    sess.disconnect();

    // Now verify legitimate spindle-off rapid + spindle start + cut + spindle stop + spindle-off park succeeds!
    let (wire_ok, st_ok) = MockV2xxWire::new();
    let sess_ok = LiveV2xxManualSession::connect_with_link(
        HardwareAuthorityLevel::Level7SpindleOutputControl,
        wire_ok,
        MockSpindlePort::new(14_000),
        mock_device(),
    )
    .unwrap();
    sess_ok.set_spindle_outputs_allowed(true);
    let mut job_ok = job;
    job_ok.steps.push(LiveDryRunStep::Linear {
        event_index: 4,
        source_line: 5,
        target_steps: [0, 0, 50],
        feed_mm_s: 20.0,
        is_rapid: true,
    });
    job_ok.total_plan_events = 5;
    sess_ok
        .start_dry_run_job(HardwareAuthorityLevel::Level7SpindleOutputControl, job_ok)
        .unwrap();
    assert_eq!(
        wait_for_phase(&sess_ok, &[LiveJobPhase::Completed, LiveJobPhase::Faulted]),
        LiveJobPhase::Completed,
        "spindle-off rapid before C6 and after C7 must succeed (err={:?})",
        sess_ok.telemetry().last_error
    );
    assert_eq!(st_ok.lock().unwrap().axis_steps, [0, 0, 50]);
    assert_eq!(st_ok.lock().unwrap().outputs_low, 0);
    sess_ok.disconnect();
}

#[test]
fn m15_action5_idle_read_error_attempts_disarm_and_reports_both_outcomes() {
    // Outcome A: idle PollStatus fails, but subsequent `0xF0 00 00` write succeeds -> ConfirmedOff!
    let (wire_a, st_a) = MockV2xxWire::new();
    let sess_a = LiveV2xxManualSession::connect_with_link(
        HardwareAuthorityLevel::Level7SpindleOutputControl,
        wire_a,
        MockSpindlePort::new(14_000),
        mock_device(),
    )
    .unwrap();
    sess_a.set_spindle_outputs_allowed(true);
    sess_a
        .set_output_bits(
            HardwareAuthorityLevel::Level7SpindleOutputControl,
            LEVEL7_SPINDLE_OUTPUT_MASK,
            0,
            None,
        )
        .unwrap();
    st_a.lock().unwrap().fail_next_poll = true;

    let deadline = Instant::now() + Duration::from_secs(2);
    while Instant::now() < deadline && sess_a.telemetry().connected {
        std::thread::sleep(Duration::from_millis(15));
    }
    let tel_a = sess_a.telemetry();
    assert!(!tel_a.connected);
    assert_eq!(st_a.lock().unwrap().outputs_low, 0);
    assert_eq!(tel_a.outputs_disarm_state, OutputsDisarmState::ConfirmedOff);
    assert_eq!(st_a.lock().unwrap().f0_history, vec![0x09, 0x00]);
    sess_a.disconnect();

    // Outcome B: idle PollStatus fails AND subsequent `0xF0 00 00` fails -> UnconfirmedUnknown!
    let (wire_b, st_b) = MockV2xxWire::new();
    let sess_b = LiveV2xxManualSession::connect_with_link(
        HardwareAuthorityLevel::Level7SpindleOutputControl,
        wire_b,
        MockSpindlePort::new(14_000),
        mock_device(),
    )
    .unwrap();
    sess_b.set_spindle_outputs_allowed(true);
    sess_b
        .set_output_bits(
            HardwareAuthorityLevel::Level7SpindleOutputControl,
            LEVEL7_SPINDLE_OUTPUT_MASK,
            0,
            None,
        )
        .unwrap();
    {
        let mut g = st_b.lock().unwrap();
        g.fail_all_f0_zero = true;
        g.fail_next_poll = true;
    }

    let deadline = Instant::now() + Duration::from_secs(2);
    while Instant::now() < deadline && sess_b.telemetry().connected {
        std::thread::sleep(Duration::from_millis(15));
    }
    let tel_b = sess_b.telemetry();
    assert!(!tel_b.connected);
    assert_eq!(
        tel_b.outputs_disarm_state,
        OutputsDisarmState::UnconfirmedUnknown
    );
    assert_eq!(st_b.lock().unwrap().f0_history, vec![0x09, 0x00]);
    sess_b.disconnect();
}

#[test]
fn m15_action6_pause_during_spindle_warmup_cuts_outputs_promptly_and_restarts_on_resume() {
    let (wire, st) = MockV2xxWire::new();
    let sess = LiveV2xxManualSession::connect_with_link(
        HardwareAuthorityLevel::Level7SpindleOutputControl,
        wire,
        MockSpindlePort::new(14_000),
        mock_device(),
    )
    .unwrap();
    sess.set_spindle_outputs_allowed(true);

    let mut job = sample_spindle_job(true);
    job.spindle_warmup_s = 2; // 2-second warmup like workshop profile
    sess.start_dry_run_job(HardwareAuthorityLevel::Level7SpindleOutputControl, job)
        .unwrap();

    // Wait until OUT1|OUT4 is active during warmup, then press Pause!
    let deadline = Instant::now() + Duration::from_secs(2);
    while Instant::now() < deadline && st.lock().unwrap().outputs_low == 0 {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(st.lock().unwrap().outputs_low, LEVEL7_SPINDLE_OUTPUT_MASK);

    let t_pause = Instant::now();
    sess.pause_job();
    assert_eq!(
        wait_for_phase(&sess, &[LiveJobPhase::Paused, LiveJobPhase::Faulted]),
        LiveJobPhase::Paused
    );
    assert!(
        t_pause.elapsed() < Duration::from_millis(500),
        "Pause during 2s warmup must cut outputs & confirm pause promptly, took {:?}",
        t_pause.elapsed()
    );
    assert_eq!(
        st.lock().unwrap().outputs_low,
        0,
        "outputs MUST be cut to 0x00 immediately on Pause during warmup"
    );

    // Now Resume -> spindle restarts cleanly, completes warmup, cuts 100 steps, and finishes with OUT=0x00!
    sess.resume_job().unwrap();
    assert_eq!(
        wait_for_phase(&sess, &[LiveJobPhase::Completed, LiveJobPhase::Faulted]),
        LiveJobPhase::Completed,
        "resumed job after warmup pause must complete cleanly (err={:?})",
        sess.telemetry().last_error
    );
    assert_eq!(st.lock().unwrap().axis_steps, [100, 0, 0]);
    assert_eq!(st.lock().unwrap().outputs_low, 0);
    sess.disconnect();
}

#[test]
fn m15_action10_l6_full_trace_never_emits_nonzero_f0_and_disarms_on_abort_and_disconnect() {
    // 1. Nominal L6 run: zero 0xF0 emitted during job; disconnect emits strictly defensive 0xF0 00 00.
    let (wire_nom, st_nom) = MockV2xxWire::new();
    let sess_nom = LiveV2xxManualSession::connect_with_link(
        HardwareAuthorityLevel::Level6AutomatedNonCuttingJob,
        wire_nom,
        MockSpindlePort::new(12_000),
        mock_device(),
    )
    .unwrap();
    sess_nom
        .start_dry_run_job(
            HardwareAuthorityLevel::Level6AutomatedNonCuttingJob,
            sample_spindle_job(false),
        )
        .unwrap();
    assert_eq!(
        wait_for_phase(&sess_nom, &[LiveJobPhase::Completed, LiveJobPhase::Faulted]),
        LiveJobPhase::Completed
    );
    assert!(
        st_nom.lock().unwrap().f0_history.is_empty(),
        "nominal L6 run emits zero 0xF0 commands"
    );
    sess_nom.disconnect();
    assert_eq!(
        st_nom.lock().unwrap().f0_history,
        vec![0x00],
        "disconnect emits strictly defensive 0xF0 00 00"
    );

    // 2. Aborted L6 run: emits strictly defensive 0xF0 00 00 (never any non-zero mask).
    let (wire_ab, st_ab) = MockV2xxWire::new();
    let sess_ab = LiveV2xxManualSession::connect_with_link(
        HardwareAuthorityLevel::Level6AutomatedNonCuttingJob,
        wire_ab,
        MockSpindlePort::new(12_000),
        mock_device(),
    )
    .unwrap();
    let dwell_l6 = LiveDryRunJob {
        run_id: 99,
        source_file: "abort-l6.sbp".to_owned(),
        plan_sha256: "abort-l6".to_owned(),
        total_plan_events: 1,
        initial_confirmed_events: 0,
        planned_duration_s: 2.0,
        safe_z_machine_steps: 500,
        max_xy_mm_s: 60.0,
        max_z_mm_s: 30.0,
        contour_config: ContourConfig::default(),
        axis_dynamics: AxisDynamics::default(),
        allow_spindle_outputs: false,
        allowed_outputs_mask: 0,
        spindle_warmup_s: 0,
        min_spindle_rpm: 6_000,
        max_spindle_rpm: 18_000,
        steps: vec![LiveDryRunStep::Dwell {
            event_index: 0,
            source_line: 1,
            duration_s: 2.0,
        }],
    };
    sess_ab
        .start_dry_run_job(
            HardwareAuthorityLevel::Level6AutomatedNonCuttingJob,
            dwell_l6,
        )
        .unwrap();
    std::thread::sleep(Duration::from_millis(40));
    sess_ab.stop_motion();
    assert_eq!(
        wait_for_phase(&sess_ab, &[LiveJobPhase::Aborted, LiveJobPhase::Faulted]),
        LiveJobPhase::Aborted
    );
    sess_ab.disconnect();
    let hist = st_ab.lock().unwrap().f0_history.clone();
    assert!(!hist.is_empty());
    assert!(
        hist.iter().all(|&b| b == 0),
        "L6 abort & disconnect may ONLY emit defensive 0xF0 00 00, got: {hist:?}"
    );
}

#[test]
fn disconnect_uses_the_final_clear_readback_even_after_a_confirmed_zero() {
    for (stuck_outputs, fail_clear, expected) in [
        (0, false, OutputsDisarmState::ConfirmedOff),
        (
            LEVEL7_SPINDLE_OUTPUT_MASK,
            false,
            OutputsDisarmState::UnconfirmedUnknown,
        ),
        (0, true, OutputsDisarmState::UnconfirmedUnknown),
    ] {
        let (wire, state) = MockV2xxWire::new();
        let session = LiveV2xxManualSession::connect_with_link(
            HardwareAuthorityLevel::Level5ManualMotion,
            wire,
            MockSpindlePort::new(14_000),
            mock_device(),
        )
        .unwrap();
        assert_eq!(
            session.telemetry().outputs_disarm_state,
            OutputsDisarmState::ConfirmedOff
        );
        {
            let mut wire = state.lock().unwrap();
            wire.stuck_outputs = stuck_outputs;
            wire.fail_all_f0_zero = fail_clear;
        }
        let telemetry = session.disconnect_and_report();
        assert_eq!(state.lock().unwrap().f0_history, [0]);
        assert_eq!(telemetry.outputs_low, stuck_outputs);
        assert_eq!(telemetry.outputs_disarm_state, expected);
        if expected == OutputsDisarmState::UnconfirmedUnknown {
            let error = telemetry.last_error.expect("disconnect warning");
            assert!(error.contains("NON CONFIRMÉE"), "{error}");
            if stuck_outputs != 0 {
                assert!(error.contains("0x09"), "{error}");
            }
        } else {
            assert!(telemetry.last_error.is_none());
        }
    }
}

#[test]
fn idle_link_loss_after_a_zero_read_cannot_confirm_disarm_at_disconnect() {
    let (wire, state) = MockV2xxWire::new();
    let session = LiveV2xxManualSession::connect_with_link(
        HardwareAuthorityLevel::Level5ManualMotion,
        wire,
        MockSpindlePort::new(14_000),
        mock_device(),
    )
    .unwrap();
    state.lock().unwrap().fail_next_poll = true;
    let deadline = Instant::now() + Duration::from_secs(2);
    while session.telemetry().connected && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(
        !session.telemetry().connected,
        "worker should have detected link loss"
    );
    let telemetry = session.disconnect_and_report();
    assert_eq!(telemetry.outputs_low, 0);
    assert_eq!(
        telemetry.outputs_disarm_state,
        OutputsDisarmState::UnconfirmedUnknown
    );
    assert!(telemetry.last_error.unwrap().contains("NON CONFIRMÉE"));
    assert!(state.lock().unwrap().f0_history.is_empty());
}

#[test]
fn m15_p0_lost_activation_reply_never_claims_confirmed_off_and_attempts_disarm() {
    // Outcome A: controller applies `0x09` ON, reply drops, disarm `0xF0 00 00` AND next idle poll ALSO fail!
    let (wire_a, st_a) = MockV2xxWire::new();
    let sess_a = LiveV2xxManualSession::connect_with_link(
        HardwareAuthorityLevel::Level7SpindleOutputControl,
        wire_a,
        MockSpindlePort::new(14_000),
        mock_device(),
    )
    .unwrap();
    sess_a.set_spindle_outputs_allowed(true);
    {
        let mut s = st_a.lock().unwrap();
        s.drop_next_f0_nonzero_reply = true;
        s.fail_all_f0_zero = true;
    }

    let err = sess_a
        .set_output_bits(
            HardwareAuthorityLevel::Level7SpindleOutputControl,
            LEVEL7_SPINDLE_OUTPUT_MASK,
            0,
            None,
        )
        .expect_err("lost reply on activation MUST return an error");
    assert!(
        err.to_string().contains("NON CONFIRMÉE") || err.to_string().contains("perdue"),
        "unexpected err: {err}"
    );
    // Now also fail the next idle poll (Codex's exact scenario): worker loses link while outputs are ON!
    st_a.lock().unwrap().fail_next_poll = true;
    std::thread::sleep(Duration::from_millis(80));
    let tel_a = sess_a.disconnect_and_report();
    assert_eq!(
        tel_a.outputs_disarm_state,
        OutputsDisarmState::UnconfirmedUnknown,
        "lost activation reply + failed disarm MUST NEVER claim ConfirmedOff!"
    );
    let hist_a = st_a.lock().unwrap().f0_history.clone();
    assert!(
        hist_a.contains(&LEVEL7_SPINDLE_OUTPUT_MASK) && hist_a.contains(&0x00),
        "worker MUST attempt defensive 0xF0 00 00 disarm after lost activation reply, got {hist_a:?}"
    );
    assert_eq!(
        st_a.lock().unwrap().outputs_low,
        LEVEL7_SPINDLE_OUTPUT_MASK,
        "fake controller retained energized outputs while link was broken"
    );

    // Outcome B: controller applies `0x09` ON, reply drops, immediate defensive `0xF0 00 00` SUCCEEDS -> ConfirmedOff!
    let (wire_b, st_b) = MockV2xxWire::new();
    let sess_b = LiveV2xxManualSession::connect_with_link(
        HardwareAuthorityLevel::Level7SpindleOutputControl,
        wire_b,
        MockSpindlePort::new(14_000),
        mock_device(),
    )
    .unwrap();
    sess_b.set_spindle_outputs_allowed(true);
    st_b.lock().unwrap().drop_next_f0_nonzero_reply = true;

    let err_b = sess_b
        .set_output_bits(
            HardwareAuthorityLevel::Level7SpindleOutputControl,
            LEVEL7_SPINDLE_OUTPUT_MASK,
            0,
            None,
        )
        .expect_err("lost activation reply must still surface error even after defensive disarm");
    assert!(err_b.to_string().contains("OUT=0x00 confirmée"));
    assert_eq!(st_b.lock().unwrap().outputs_low, 0x00);
    assert_eq!(
        sess_b.telemetry().outputs_disarm_state,
        OutputsDisarmState::ConfirmedOff
    );
    sess_b.disconnect();
}

#[test]
fn m15_p1_inflight_output_activation_timeout_reports_pending_not_cancelled_and_updates_telemetry() {
    let (wire, st) = MockV2xxWire::new();
    let sess = LiveV2xxManualSession::connect_with_link(
        HardwareAuthorityLevel::Level7SpindleOutputControl,
        wire,
        MockSpindlePort::new(14_000),
        mock_device(),
    )
    .unwrap();
    sess.set_spindle_outputs_allowed(true);

    // Delay the reply of the in-flight `0xF0` write beyond the caller's timeout (`Point 2`).
    st.lock().unwrap().f0_nonzero_reply_delay_ms = 220;
    let err = sess
        .set_output_bits_with_timeout(
            HardwareAuthorityLevel::Level7SpindleOutputControl,
            0x10,
            0,
            None,
            Duration::from_millis(80),
        )
        .expect_err("in-flight timeout must return error");
    let msg = err.to_string();
    assert!(
        msg.contains("déjà transmise") && msg.contains("confirmation en attente"),
        "in-flight timeout MUST report pending/unknown state, got: {msg}"
    );
    assert!(
        !msg.contains("demande annulée"),
        "in-flight timeout MUST NEVER claim request was cancelled, got: {msg}"
    );

    // Wait for the late reply to arrive and confirm telemetry honestly shows the relay is ON!
    std::thread::sleep(Duration::from_millis(260));
    let tel = sess.telemetry();
    assert_eq!(tel.outputs_low, 0x10);
    assert_eq!(tel.outputs_disarm_state, OutputsDisarmState::Active);
    sess.disconnect();
}

#[test]
fn m15_p1_relock_during_pre_on_poll_prevents_spindle_start_and_zero_steps() {
    let (wire, st) = MockV2xxWire::new();
    let (com7_tx, com7_rx) = mpsc::channel::<()>();
    let mut spindle = MockSpindlePort::new(14_000);
    spindle.read_delay_ms = 60;
    spindle.on_read_started = Some(com7_tx);

    let sess = LiveV2xxManualSession::connect_with_link(
        HardwareAuthorityLevel::Level7SpindleOutputControl,
        wire,
        spindle,
        mock_device(),
    )
    .unwrap();
    sess.set_spindle_outputs_allowed(true);

    // Revoke L7 specifically DURING the final `ST50` PollStatus that happens AFTER `COM7` and
    // RIGHT BEFORE `0xF0 0x09` (`Point 3`)!
    let com7_done = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let com7_done_hook = Arc::clone(&com7_done);
    let sess_revoked_flag = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let (hook_tx, hook_rx) = mpsc::channel::<()>();
    let (resume_poll_tx, resume_poll_rx) = mpsc::channel::<()>();
    st.lock().unwrap().on_poll_hook = Some(Box::new(move |_count| {
        if com7_done_hook.load(std::sync::atomic::Ordering::SeqCst)
            && !sess_revoked_flag.swap(true, std::sync::atomic::Ordering::SeqCst)
        {
            let _ = hook_tx.send(());
            let _ = resume_poll_rx.recv_timeout(Duration::from_secs(2));
        }
    }));

    let job = LiveDryRunJob {
        run_id: 77,
        source_file: "relock-pre-on.sbp".to_owned(),
        plan_sha256: "relock-pre-on".to_owned(),
        total_plan_events: 3,
        initial_confirmed_events: 0,
        planned_duration_s: 1.0,
        safe_z_machine_steps: 500,
        max_xy_mm_s: 60.0,
        max_z_mm_s: 30.0,
        contour_config: ContourConfig::default(),
        axis_dynamics: AxisDynamics::default(),
        allow_spindle_outputs: true,
        allowed_outputs_mask: LEVEL7_SPINDLE_OUTPUT_MASK,
        spindle_warmup_s: 0,
        min_spindle_rpm: 6_000,
        max_spindle_rpm: 18_000,
        steps: vec![
            LiveDryRunStep::SpindleStart {
                event_index: 0,
                source_line: 1,
            },
            LiveDryRunStep::Linear {
                event_index: 1,
                source_line: 2,
                target_steps: [100, 0, 0],
                feed_mm_s: 20.0,
                is_rapid: false,
            },
            LiveDryRunStep::SpindleStop {
                event_index: 2,
                source_line: 3,
            },
        ],
    };

    sess.start_dry_run_job(HardwareAuthorityLevel::Level7SpindleOutputControl, job)
        .unwrap();
    com7_rx
        .recv_timeout(Duration::from_secs(2))
        .expect("COM7 read started");
    com7_done.store(true, std::sync::atomic::Ordering::SeqCst);
    hook_rx
        .recv_timeout(Duration::from_secs(2))
        .expect("final pre-ON ST50 poll reached");
    // Revoke L7 RIGHT INSIDE that last ST50 poll!
    sess.set_spindle_outputs_allowed(false);
    let _ = resume_poll_tx.send(());

    assert_eq!(
        wait_for_phase(&sess, &[LiveJobPhase::Completed, LiveJobPhase::Faulted]),
        LiveJobPhase::Faulted,
        "revoking L7 during pre-ON poll MUST fault and prevent spindle start"
    );
    let s = st.lock().unwrap();
    assert!(
        s.f0_history.iter().all(|&b| b == 0),
        "ZERO non-zero 0xF0 allowed after L7 relock during pre-ON poll, got {:?}",
        s.f0_history
    );
    assert_eq!(
        s.axis_steps,
        [0, 0, 0],
        "ZERO cutting steps allowed after L7 relock"
    );
    drop(s);
    sess.disconnect();
}
