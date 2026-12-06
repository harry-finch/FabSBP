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
