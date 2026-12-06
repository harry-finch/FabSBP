//! Transport, ShopBot V2xx (`COM6`, fw `222`) wire codec, `SpindleControl` (`COM7`)
//! Modbus RTU codec, offline `USBPcap` replay verifier, deterministic fake controller
//! (`M3.2` / `R-004`), and explicitly gated read-only live USB probe (`M4.1` / `R-005`).

pub mod fake;
pub mod live_constrained_motion;
pub mod live_dry_run;
pub mod live_manual;
pub mod live_non_motion;
pub mod live_readonly;
pub mod live_spindle;
pub mod motion_planner;
pub mod pcap;
pub mod spindle_modbus;
pub mod stepgen;
pub mod v2xx;

use fabsbp_core::HardwareAuthorityLevel;
use thiserror::Error;

/// Errors produced by the protocol, replay, and fake-controller boundary.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum ProtocolError {
    #[error(
        "autorité matérielle insuffisante : niveau actif {active:?}, niveau requis {required:?}"
    )]
    AuthorityDenied {
        active: HardwareAuthorityLevel,
        required: HardwareAuthorityLevel,
    },
    #[error("aucun pilote matériel USB réel n'est déverrouillé à ce jalon")]
    DriverNotUnlocked,
    #[error("longueur de trame invalide ({context}) : attendu {expected}, reçu {actual}")]
    InvalidFrameLength {
        context: &'static str,
        expected: usize,
        actual: usize,
    },
    #[error("opcode contrôleur inconnu : 0x{0:02X}")]
    UnknownOpcode(u8),
    #[error("somme de contrôle de bloc invalide : attendu 0x{expected:02X}, reçu 0x{actual:02X}")]
    ChecksumMismatch { expected: u8, actual: u8 },
    #[error("flux de pas tronqué à l'octet {offset}")]
    TruncatedStepStream { offset: usize },
    #[error("opcode de flux de pas inconnu 0x{byte:02X} à l'octet {offset}")]
    UnknownStepOpcode { offset: usize, byte: u8 },
    #[error("CRC-16 Modbus invalide : attendu 0x{expected:04X}, reçu 0x{actual:04X}")]
    ModbusCrcMismatch { expected: u16, actual: u16 },
    #[error("réponse Modbus RTU inattendue")]
    InvalidModbusResponse,
    #[error("format de capture USBPcap invalide : {0}")]
    InvalidCaptureFormat(String),
    #[error("erreur d'entrée/sortie : {0}")]
    Io(String),
    #[error("tampon circulaire du contrôleur plein (8/8 emplacements occupés)")]
    RingBufferFull,
    #[error("liaison contrôleur déconnectée")]
    Disconnected,
    #[error("violation des bornes M11 (LEVEL 4) : {0}")]
    ConstrainedMotionBoundViolation(String),
    #[error("blocage sécurité pré-vol M11 : {0}")]
    PreFlightSafetyBlocked(String),
}

/// Guard ensuring no live I/O can occur below the explicitly granted authority level.
pub fn ensure_authority(
    active: HardwareAuthorityLevel,
    required: HardwareAuthorityLevel,
) -> Result<(), ProtocolError> {
    if active < required {
        return Err(ProtocolError::AuthorityDenied { active, required });
    }
    Ok(())
}

/// Base transport metadata trait shared by offline, fake, and future gated live transports.
pub trait ControllerTransport {
    fn transport_name(&self) -> &'static str;
    fn max_authority(&self) -> HardwareAuthorityLevel;
}

/// Null transport guaranteeing zero hardware traffic at `LEVEL 0`.
#[derive(Debug, Default, Clone, Copy)]
pub struct OfflineNullTransport;

impl ControllerTransport for OfflineNullTransport {
    fn transport_name(&self) -> &'static str {
        "offline-null"
    }

    fn max_authority(&self) -> HardwareAuthorityLevel {
        HardwareAuthorityLevel::Level0OfflineOnly
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::{
        BlockDeliveryState, DriverLifecycleState, FakeSpindleModbus, FakeV2xxController,
        InjectedFault, V2xxByteTransport,
    };
    use crate::pcap::replay_capture_file;
    use crate::spindle_modbus::{
        decode_read_rpm_response, decode_write_rpm_ack, encode_read_rpm_request,
        encode_write_rpm_request, SPINDLE_MODBUS_SLAVE,
    };
    use crate::v2xx::{
        decode_step_stream, frame_motion_block, input_bits, output_bits, V2xxControlCommand,
        V2xxMotionAck6, V2xxStatus50, V2XX_FIRMWARE_222,
    };
    use std::path::PathBuf;

    fn decode_hex(hex: &str) -> Vec<u8> {
        (0..hex.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).expect("valid hex"))
            .collect()
    }

    fn workspace_root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("crates/")
            .parent()
            .expect("workspace root")
            .to_path_buf()
    }

    #[test]
    fn level_zero_denies_live_read_only_access() {
        let result = ensure_authority(
            HardwareAuthorityLevel::Level0OfflineOnly,
            HardwareAuthorityLevel::Level2ReadOnlyLive,
        );
        assert!(matches!(result, Err(ProtocolError::AuthorityDenied { .. })));

        // Both live read-only probes must fail closed at LEVEL 0 before touching USB.
        let v2xx_res = crate::live_readonly::probe_v2xx_read_only(
            HardwareAuthorityLevel::Level0OfflineOnly,
            crate::live_readonly::V2xxReadOnlyProbeConfig::default(),
            |_| {},
        );
        assert!(matches!(
            v2xx_res,
            Err(ProtocolError::AuthorityDenied { .. })
        ));

        let spindle_res = crate::live_readonly::probe_spindle_read_only(
            HardwareAuthorityLevel::Level0OfflineOnly,
        );
        assert!(matches!(
            spindle_res,
            Err(ProtocolError::AuthorityDenied { .. })
        ));
    }

    #[test]
    fn classifies_shopbot_cp210x_serials_unambiguously() {
        use crate::live_readonly::{classify_shopbot_serial, ShopBotUsbRole};

        assert_eq!(
            classify_shopbot_serial(Some("SHOPBOTCONTROLLER00001")),
            ShopBotUsbRole::V2xxController
        );
        assert_eq!(
            classify_shopbot_serial(Some("SPINDLECONTROL000000")),
            ShopBotUsbRole::SpindleControl
        );
        assert_eq!(
            classify_shopbot_serial(Some("OTHER_CP210X_1234")),
            ShopBotUsbRole::UnknownShopBotCp210x
        );
        assert_eq!(
            classify_shopbot_serial(None),
            ShopBotUsbRole::UnknownShopBotCp210x
        );
    }

    #[test]
    fn level_two_denies_level_three_non_motion_writes_before_usb() {
        let err = live_non_motion::run_v2xx_non_motion_test(
            HardwareAuthorityLevel::Level2ReadOnlyLive,
            live_non_motion::V2xxNonMotionConfig::default(),
        )
        .unwrap_err();
        assert_eq!(
            err,
            ProtocolError::AuthorityDenied {
                active: HardwareAuthorityLevel::Level2ReadOnlyLive,
                required: HardwareAuthorityLevel::Level3ControlledNonMotionWrite,
            }
        );
        let sp_err = live_non_motion::run_spindle_non_motion_rpm_test(
            HardwareAuthorityLevel::Level2ReadOnlyLive,
            10_000,
        )
        .unwrap_err();
        assert_eq!(
            sp_err,
            ProtocolError::AuthorityDenied {
                active: HardwareAuthorityLevel::Level2ReadOnlyLive,
                required: HardwareAuthorityLevel::Level3ControlledNonMotionWrite,
            }
        );
    }

    fn assert_spindle_modbus_sample(sample: &serde_json::Value) {
        assert_eq!(
            encode_read_rpm_request(SPINDLE_MODBUS_SLAVE).as_slice(),
            decode_hex(sample["read_rpm_out_hex"].as_str().unwrap()).as_slice()
        );
        assert_eq!(
            decode_read_rpm_response(
                &decode_hex(sample["read_rpm_10000_in_hex"].as_str().unwrap()),
                SPINDLE_MODBUS_SLAVE
            )
            .unwrap(),
            10_000
        );
        assert_eq!(
            encode_write_rpm_request(SPINDLE_MODBUS_SLAVE, 10_000).as_slice(),
            decode_hex(sample["write_rpm_10000_out_hex"].as_str().unwrap()).as_slice()
        );
        assert_eq!(
            encode_write_rpm_request(SPINDLE_MODBUS_SLAVE, 12_000).as_slice(),
            decode_hex(sample["write_rpm_12000_out_hex"].as_str().unwrap()).as_slice()
        );
        decode_write_rpm_ack(
            &decode_hex(sample["write_rpm_ack_in_hex"].as_str().unwrap()),
            SPINDLE_MODBUS_SLAVE,
        )
        .unwrap();
    }

    #[test]
    fn decodes_all_m2_annotated_wire_samples_faithfully() {
        let path = workspace_root().join("docs/protocol/samples/m2-annotated-samples.json");
        let raw = std::fs::read_to_string(path).expect("m2 samples json readable");
        let json_root: serde_json::Value = serde_json::from_str(&raw).expect("valid json");
        let samples = json_root["samples"].as_array().expect("samples array");

        for sample in samples {
            match sample["id"].as_str().expect("sample id") {
                "poll_idle" => {
                    let out = decode_hex(sample["out_hex"].as_str().unwrap());
                    assert_eq!(
                        V2xxControlCommand::decode(&out).unwrap(),
                        V2xxControlCommand::PollStatus
                    );
                    let st = V2xxStatus50::decode(&decode_hex(sample["in_hex"].as_str().unwrap()))
                        .unwrap();
                    assert_eq!(st.firmware_version, V2XX_FIRMWARE_222);
                    assert_eq!(st.axis_steps, [0, 0, 0]);
                    assert!(!st.out1_spindle_on());
                }
                "set_outputs_out1_out4" => {
                    let cmd = V2xxControlCommand::decode(&decode_hex(
                        sample["out_hex"].as_str().unwrap(),
                    ))
                    .unwrap();
                    assert_eq!(
                        cmd,
                        V2xxControlCommand::SetOutputs {
                            low: 0x09,
                            high: 0x00
                        }
                    );
                }
                "set_axis_registers_z_plate_3_2mm" => {
                    let cmd = V2xxControlCommand::decode(&decode_hex(
                        sample["out_hex"].as_str().unwrap(),
                    ))
                    .unwrap();
                    assert_eq!(
                        cmd,
                        V2xxControlCommand::WriteAxisPositions([0, 0, 289, 0, 0, 0, 0, 0])
                    );
                }
                "ack6_ring_buffer_flow" => {
                    let ack =
                        V2xxMotionAck6::decode(&decode_hex(sample["in_hex"].as_str().unwrap()))
                            .unwrap();
                    assert_eq!(ack.free_slots, 7);
                    assert_eq!(ack.block_seq, 1);
                }
                "bytecode_timer_transition_slow_to_fast" => {
                    let stream = decode_step_stream(&decode_hex(
                        sample["stream_slice_hex"].as_str().unwrap(),
                    ))
                    .unwrap();
                    assert_eq!(stream.delta_steps, [4, 0, 0]);
                    assert_eq!(stream.last_timer_reload, Some(0xF038));
                }
                "bytecode_stop_on_input_in1_in2_in3" => {
                    let z_stream = decode_step_stream(&decode_hex(
                        sample["z_probe_in1_hex"].as_str().unwrap(),
                    ))
                    .unwrap();
                    assert!(z_stream.stop_conditions[0].is_triggered(0x0F, 0x0F));
                    assert!(!z_stream.stop_conditions[0].is_triggered(0x1F, 0x0F));

                    let x_stream =
                        decode_step_stream(&decode_hex(sample["x_home_in2_hex"].as_str().unwrap()))
                            .unwrap();
                    assert!(x_stream.stop_conditions[0].is_triggered(0x2F, 0x0F));
                    assert!(!x_stream.stop_conditions[0].is_triggered(0x0F, 0x0F));

                    let y_stream =
                        decode_step_stream(&decode_hex(sample["y_home_in3_hex"].as_str().unwrap()))
                            .unwrap();
                    assert!(y_stream.stop_conditions[0].is_triggered(0x4F, 0x0F));
                    assert!(!y_stream.stop_conditions[0].is_triggered(0x0F, 0x0F));
                }
                "spindle_com7_modbus_rtu" => assert_spindle_modbus_sample(sample),
                _ => {}
            }
        }
    }

    #[test]
    fn fake_controller_separates_buffering_from_execution_and_supports_faults() {
        let mut fake = FakeV2xxController::default();

        // Identity + outputs
        let id = fake
            .exchange_control(&V2xxControlCommand::ReadIdentity64.encode())
            .unwrap();
        assert!(String::from_utf8_lossy(&id).starts_with("PRSS052016I2S"));

        let st_out = V2xxStatus50::decode(
            &fake
                .exchange_control(
                    &V2xxControlCommand::SetOutputs {
                        low: output_bits::OUT1_SPINDLE | output_bits::OUT4_AUX,
                        high: 0,
                    }
                    .encode(),
                )
                .unwrap(),
        )
        .unwrap();
        assert!(st_out.out1_spindle_on());
        assert!(st_out.out4_aux_on());

        // Stream 3 +X steps in a 192-byte block
        let payload = [
            0x74, 0x00, 0x40, 0x01, 0x00, 0x00, 0x00, 0x00, 0xE5, 0x7A, 0x02, 0x02, 0x02, 0x78,
        ];
        let block = frame_motion_block(&payload, 192).unwrap();
        let ack = fake.send_motion_block(&block).unwrap();
        assert_eq!(ack.free_slots, 7);
        assert_eq!(ack.block_seq, 1);
        assert_eq!(fake.lifecycle, DriverLifecycleState::Streaming);
        // Hardware counters have NOT moved yet until drained!
        assert_eq!(fake.axis_steps, [0, 0, 0]);

        let delivery = fake.drain_motion_buffer().unwrap();
        assert_eq!(
            delivery,
            BlockDeliveryState::ExecutionConfirmed {
                axis_steps: [3, 0, 0],
                total_steps_mod65536: 3,
            }
        );

        // Corrupt checksum fails closed
        let mut bad = block.clone();
        bad[191] ^= 0xFF;
        assert!(matches!(
            fake.send_motion_block(&bad),
            Err(ProtocolError::ChecksumMismatch { .. })
        ));

        // Fault injection: IN4 stop + disconnect
        fake.injected_fault = InjectedFault::TriggerStopInputIn4;
        let st_fault = V2xxStatus50::decode(
            &fake
                .exchange_control(&V2xxControlCommand::PollStatus.encode())
                .unwrap(),
        )
        .unwrap();
        assert!(st_fault.in4_stop_triggered());
        assert_eq!(fake.lifecycle, DriverLifecycleState::Faulted);

        fake.injected_fault = InjectedFault::DisconnectOnNextTransfer;
        assert_eq!(
            fake.exchange_control(&V2xxControlCommand::PollStatus.encode()),
            Err(ProtocolError::Disconnected)
        );
        assert_eq!(fake.lifecycle, DriverLifecycleState::Disconnected);
    }

    #[test]
    fn fake_controller_honors_hardware_stop_on_input_and_fake_spindle_modbus() {
        let mut fake = FakeV2xxController::default();
        fake.set_input_bit(input_bits::IN2_X_PROX, true);
        // X homing stream armed on IN2 (0x00 / 0x20) must stop immediately without advancing steps
        let payload = [
            0x74, 0x00, 0x40, 0x00, 0x00, 0x00, 0x00, 0x20, 0xD9, 0x3E, 0x02, 0x02, 0x78,
        ];
        let block = frame_motion_block(&payload, 192).unwrap();
        fake.send_motion_block(&block).unwrap();
        fake.drain_motion_buffer().unwrap();
        assert_eq!(fake.axis_steps, [0, 0, 0]);

        // Fake COM7 SpindleControl Modbus RTU
        let mut vfd = FakeSpindleModbus::default();
        let write_req = encode_write_rpm_request(SPINDLE_MODBUS_SLAVE, 14_500);
        let ack = vfd.exchange(&write_req).unwrap();
        decode_write_rpm_ack(&ack, SPINDLE_MODBUS_SLAVE).unwrap();
        let read_req = encode_read_rpm_request(SPINDLE_MODBUS_SLAVE);
        let read_resp = vfd.exchange(&read_req).unwrap();
        assert_eq!(
            decode_read_rpm_response(&read_resp, SPINDLE_MODBUS_SLAVE).unwrap(),
            14_500
        );
    }

    #[test]
    fn replays_local_m2_pcapng_captures_when_present_in_workshop_checkout() {
        let dir = workspace_root().join("docs/protocol/collecte-m2/captures");
        if !dir.is_dir() {
            return;
        }
        let mut total_blocks = 0_usize;
        let mut total_modbus = 0_usize;
        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().and_then(|e| e.to_str()) != Some("pcapng") {
                continue;
            }
            let report = replay_capture_file(&path)
                .unwrap_or_else(|e| panic!("replay failed for {}: {e}", path.display()));
            total_blocks += report.v2xx_motion_blocks_verified;
            total_modbus += report.spindle_modbus_frames_verified;
        }
        assert_eq!(
            total_blocks, 507,
            "all 507 M2 motion blocks must pass checksum + decode"
        );
        assert!(
            total_modbus >= 20,
            "all COM7 Modbus RTU frames in 08-spindle must pass CRC-16"
        );
    }

    #[test]
    fn stepgen_roundtrips_linear_and_arc_motions_with_zero_step_error() {
        use crate::stepgen::{
            encode_arc_steps, encode_linear_steps, mm_to_steps, V2XX_CUT_BLOCK_LEN,
            V2XX_RAPID_BLOCK_LEN,
        };
        use crate::v2xx::{verify_motion_block, HardwareStopCondition};
        use fabsbp_core::Point3Mm;

        // 1. 3D linear move at rapid speed (high timer reload -> 0x6x short opcode)
        let target_delta = [2887, -1443, 902];
        let blocks = encode_linear_steps(
            target_delta,
            9_144.0,
            V2XX_RAPID_BLOCK_LEN,
            HardwareStopCondition::NONE,
        )
        .unwrap();
        assert!(!blocks.is_empty());
        let mut concat = Vec::new();
        for blk in &blocks {
            assert_eq!(blk.len(), V2XX_RAPID_BLOCK_LEN);
            concat.extend_from_slice(verify_motion_block(blk).unwrap());
        }
        let decoded = decode_step_stream(&concat).unwrap();
        assert_eq!(decoded.delta_steps, target_delta);
        assert!(decoded.ended_cleanly);

        // 2. Semi-circle CG arc (radius 20 mm) with exact ±0 step endpoint match
        let start = Point3Mm {
            x: 0.0,
            y: 0.0,
            z: 10.0,
        };
        let end = Point3Mm {
            x: 40.0,
            y: 0.0,
            z: 10.0,
        };
        let start_steps = mm_to_steps(start);
        let end_steps = mm_to_steps(end);
        let arc_blocks = encode_arc_steps(
            start_steps,
            end,
            (20.0, 0.0),
            true,
            1_500.0,
            V2XX_CUT_BLOCK_LEN,
        )
        .unwrap();
        let mut arc_concat = Vec::new();
        for blk in &arc_blocks {
            assert_eq!(blk.len(), V2XX_CUT_BLOCK_LEN);
            arc_concat.extend_from_slice(verify_motion_block(blk).unwrap());
        }
        let arc_decoded = decode_step_stream(&arc_concat).unwrap();
        assert_eq!(
            [
                start_steps[0] + arc_decoded.delta_steps[0],
                start_steps[1] + arc_decoded.delta_steps[1],
                start_steps[2] + arc_decoded.delta_steps[2],
            ],
            end_steps
        );
        assert!(arc_decoded.ended_cleanly);
    }

    #[test]
    fn constrained_motion_fails_closed_on_authority_and_bounds() {
        use crate::live_constrained_motion::{
            build_constrained_motion_blocks, run_v2xx_constrained_motion, ConstrainedAxis,
            V2xxConstrainedMotionConfig,
        };

        let nominal = V2xxConstrainedMotionConfig {
            axis: ConstrainedAxis::X,
            distance_mm: 1.0,
            speed_mm_s: 5.0,
            controlled_stop: false,
        };

        // Level 3 must be denied BEFORE opening USB.
        let denied = run_v2xx_constrained_motion(
            HardwareAuthorityLevel::Level3ControlledNonMotionWrite,
            nominal,
        );
        assert!(matches!(denied, Err(ProtocolError::AuthorityDenied { .. })));

        // Distance > 5.0 mm must be denied BEFORE opening USB.
        let too_far = run_v2xx_constrained_motion(
            HardwareAuthorityLevel::Level4ConstrainedMotion,
            V2xxConstrainedMotionConfig {
                distance_mm: 5.1,
                ..nominal
            },
        );
        assert!(matches!(
            too_far,
            Err(ProtocolError::ConstrainedMotionBoundViolation(_))
        ));

        // Speed > 10.0 mm/s or < 3.5 mm/s must be denied BEFORE opening USB.
        let too_fast = run_v2xx_constrained_motion(
            HardwareAuthorityLevel::Level4ConstrainedMotion,
            V2xxConstrainedMotionConfig {
                speed_mm_s: 10.5,
                ..nominal
            },
        );
        assert!(matches!(
            too_fast,
            Err(ProtocolError::ConstrainedMotionBoundViolation(_))
        ));

        let too_slow = run_v2xx_constrained_motion(
            HardwareAuthorityLevel::Level4ConstrainedMotion,
            V2xxConstrainedMotionConfig {
                speed_mm_s: 2.0,
                ..nominal
            },
        );
        assert!(matches!(
            too_slow,
            Err(ProtocolError::ConstrainedMotionBoundViolation(_))
        ));

        // Valid 1 mm and 5 mm moves encode exact ±0 step 192 B blocks.
        let prep_1 = build_constrained_motion_blocks(nominal).unwrap();
        assert_eq!(prep_1.blocks.len(), 1);
        assert_eq!(prep_1.planned_full_delta_steps, [72, 0, 0]);
        assert_eq!(prep_1.sent_delta_steps, [72, 0, 0]);

        // Valid controlled-stop move on 5 mm produces 2 blocks stopping cleanly mid-move.
        let prep_stop = build_constrained_motion_blocks(V2xxConstrainedMotionConfig {
            axis: ConstrainedAxis::X,
            distance_mm: 5.0,
            speed_mm_s: 5.0,
            controlled_stop: true,
        })
        .unwrap();
        assert_eq!(prep_stop.blocks.len(), 2);
        assert_eq!(prep_stop.planned_full_delta_steps, [361, 0, 0]);
        assert!(
            prep_stop.sent_delta_steps[0] > 0
                && prep_stop.sent_delta_steps[0] < prep_stop.planned_full_delta_steps[0]
        );
        assert_eq!(prep_stop.sent_delta_steps[1], 0);
        assert_eq!(prep_stop.sent_delta_steps[2], 0);
    }

    #[test]
    fn live_manual_denies_level_four_before_usb_and_ramps_exact_steps() {
        use crate::live_manual::{encode_ramped_linear_steps, LiveV2xxManualSession};

        let denied =
            LiveV2xxManualSession::connect(HardwareAuthorityLevel::Level4ConstrainedMotion);
        assert!(matches!(denied, Err(ProtocolError::AuthorityDenied { .. })));

        // 50 mm XY ramped move + 10 mm Z ramped move + diagonal 3D move: all exact ±0 steps.
        for (delta, speed) in [
            ([72, 0, 0], 5.0),
            ([3609, 0, 0], 35.0),
            ([0, -1444, 0], 25.0),
            ([0, 0, 902], 15.0),
            ([722, -722, 0], 30.0),
        ] {
            let blocks = encode_ramped_linear_steps(delta, speed).unwrap();
            assert!(!blocks.is_empty());
            let mut concat = Vec::new();
            for blk in &blocks {
                assert_eq!(blk.len(), 192);
                concat.extend_from_slice(crate::v2xx::verify_motion_block(blk).unwrap());
            }
            let decoded = decode_step_stream(&concat).unwrap();
            assert!(decoded.ended_cleanly);
            assert_eq!(decoded.delta_steps, delta);
        }
    }

    #[test]
    fn live_dry_run_arc_encodes_exact_steps_and_enforces_level_six_authority() {
        use crate::live_dry_run::encode_ramped_arc_steps;
        use crate::stepgen::mm_to_steps;
        use fabsbp_core::Point3Mm;

        let denied = ensure_authority(
            HardwareAuthorityLevel::Level5ManualMotion,
            HardwareAuthorityLevel::Level6AutomatedNonCuttingJob,
        );
        assert!(matches!(denied, Err(ProtocolError::AuthorityDenied { .. })));

        // Exact test-air-m2.sbp semicircle arc: (0,0,10) -> (40,0,10), center offset (20,0), CW.
        let start = mm_to_steps(Point3Mm {
            x: 0.0,
            y: 0.0,
            z: 10.0,
        });
        let target = Point3Mm {
            x: 40.0,
            y: 0.0,
            z: 10.0,
        };
        let end = mm_to_steps(target);
        let blocks = encode_ramped_arc_steps(start, target, (20.0, 0.0), true, 15.0).unwrap();
        assert!(!blocks.is_empty());
        let mut concat = Vec::new();
        for blk in &blocks {
            assert_eq!(blk.len(), 192);
            concat.extend_from_slice(crate::v2xx::verify_motion_block(blk).unwrap());
        }
        let decoded = decode_step_stream(&concat).unwrap();
        assert!(decoded.ended_cleanly);
        assert_eq!(
            decoded.delta_steps,
            [end[0] - start[0], end[1] - start[1], end[2] - start[2]]
        );
    }

    #[test]
    fn continuous_polyline_chains_circle_chords_and_preserves_negative_return_direction() {
        use crate::live_dry_run::{
            compute_cumulative_block_steps, encode_continuous_polyline, PolylineSegment,
        };
        use crate::live_manual::encode_ramped_linear_steps;
        use crate::stepgen::mm_to_steps;
        use fabsbp_core::Point3Mm;

        // 1. Negative -X groove return (like trophee.sbp X=87.7 -> X=35.7): EVERY block must decrease X!
        let start_ret = mm_to_steps(Point3Mm {
            x: 87.72,
            y: 58.19,
            z: -2.33,
        });
        let end_ret = mm_to_steps(Point3Mm {
            x: 35.71,
            y: 58.19,
            z: -2.33,
        });
        let delta_ret = [
            end_ret[0] - start_ret[0],
            end_ret[1] - start_ret[1],
            end_ret[2] - start_ret[2],
        ];
        let ret_blocks = encode_ramped_linear_steps(delta_ret, 37.4).unwrap();
        assert!(ret_blocks.len() > 5);
        let cum_ret = compute_cumulative_block_steps(start_ret, &ret_blocks);
        assert_eq!(cum_ret.len(), ret_blocks.len());
        let mut prev_x = start_ret[0];
        for pos in &cum_ret {
            assert!(
                pos[0] <= prev_x,
                "negative -X return must never jump forward: prev={prev_x}, cur={}",
                pos[0]
            );
            prev_x = pos[0];
        }
        assert_eq!(*cum_ret.last().unwrap(), end_ret);

        // 2. 60-chord tessellated circle (like trophee.sbp Contour 1) -> 1 single continuous stream, ±0 steps.
        let radius = 55.0_f64;
        let cx = 60.0_f64;
        let cy = 60.0_f64;
        let z = -2.4_f64;
        let start_circle = mm_to_steps(Point3Mm {
            x: cx + radius,
            y: cy,
            z,
        });
        let mut segs = Vec::new();
        for i in 1..=60_u16 {
            let a = (f64::from(i) / 60.0) * std::f64::consts::TAU;
            segs.push(PolylineSegment {
                event_index: 100 + usize::from(i),
                target_steps: mm_to_steps(Point3Mm {
                    x: cx + radius * a.cos(),
                    y: cy + radius * a.sin(),
                    z,
                }),
                feed_mm_s: 37.4,
            });
        }
        let encoded = encode_continuous_polyline(start_circle, &segs).unwrap();
        assert!(encoded.blocks.len() > 20);
        assert_eq!(encoded.block_cum_steps.len(), encoded.blocks.len());
        assert_eq!(encoded.block_event_indices.len(), encoded.blocks.len());
        // Full closed circle returns to exact start_circle (±0 steps!).
        assert_eq!(*encoded.block_cum_steps.last().unwrap(), start_circle);
        // Event indices advance monotonically across the continuous circle.
        for pair in encoded.block_event_indices.windows(2) {
            assert!(pair[1] >= pair[0]);
        }
    }

    #[test]
    fn jog_lease_expires_on_client_loss_and_rejects_stale_or_foreign_renewal() {
        use crate::live_manual::{JogLeaseState, CONTINUOUS_JOG_LEASE_TTL};
        use std::time::{Duration, Instant};

        let mut state = JogLeaseState::default();
        let t0 = Instant::now();
        let lease1 = state.start(t0, CONTINUOUS_JOG_LEASE_TTL);
        assert!(state.is_valid(lease1, t0 + Duration::from_millis(100)));
        assert_eq!(
            state.active_lease_id(t0 + Duration::from_millis(100)),
            Some(lease1)
        );

        // Foreign / wrong lease ID cannot renew lease1.
        assert!(!state.renew(
            lease1 + 99,
            t0 + Duration::from_millis(120),
            CONTINUOUS_JOG_LEASE_TTL
        ));

        // Legitimate owner renewal extends deadline monotonically.
        assert!(state.renew(
            lease1,
            t0 + Duration::from_millis(200),
            CONTINUOUS_JOG_LEASE_TTL
        ));
        assert!(state.is_valid(lease1, t0 + Duration::from_millis(500)));

        // Client freeze/loss past TTL invalidates lease and prevents late/reconnected renewal.
        let t_expired = t0 + Duration::from_millis(200) + CONTINUOUS_JOG_LEASE_TTL;
        assert!(!state.is_valid(lease1, t_expired));
        assert_eq!(state.active_lease_id(t_expired), None);
        assert!(!state.renew(
            lease1,
            t_expired + Duration::from_millis(10),
            CONTINUOUS_JOG_LEASE_TTL
        ));

        // Explicit stop/revoke invalidates immediately.
        let lease2 = state.start(t_expired, CONTINUOUS_JOG_LEASE_TTL);
        assert_ne!(lease2, lease1);
        state.revoke(None);
        assert!(!state.is_valid(lease2, t_expired + Duration::from_millis(1)));
    }

    #[test]
    fn worker_arbitration_blocks_concurrent_ops_and_preserves_early_stop() {
        use crate::live_manual::WorkerArbitration;

        let mut arb = WorkerArbitration::default();
        assert!(!arb.is_busy());

        // Admit a job synchronously before worker thread picks it up.
        let job_op = arb.try_admit(true).expect("job admitted");
        assert!(arb.is_busy());

        // Second job or manual move during running/paused job is strictly rejected (never queued).
        assert!(arb.try_admit(false).is_err());
        assert!(arb.try_admit(true).is_err());

        // Stop arriving BEFORE worker picks up job_op is preserved and never lost!
        arb.cancel_active();
        assert!(arb.is_cancelled(job_op));

        // Finishing the cancelled op re-opens admission cleanly for a subsequent move.
        arb.finish(job_op);
        assert!(!arb.is_busy());
        assert!(!arb.is_cancelled(job_op));

        let manual_op = arb.try_admit(false).expect("manual admitted after finish");
        assert!(!arb.is_cancelled(manual_op));
        arb.finish(manual_op);
        assert!(!arb.is_busy());
    }

    #[test]
    fn abort_disarm_sequence_handles_nominal_second_stop_retract_error_disarm_error_and_in4() {
        use crate::live_dry_run::{run_abort_disarm_sequence, LiveJobPhase};
        use std::sync::atomic::{AtomicBool, Ordering};
        use std::sync::Arc;

        let ok_status = || {
            let mut raw = [0_u8; 50];
            raw[0] = 222;
            V2xxStatus50::decode(&raw).expect("valid ST50")
        };

        let mut ctx = ();
        // 1. Clean software abort -> retract ok, 0xC0 ok, ST50 clean -> Aborted.
        let flag = Arc::new(AtomicBool::new(false));
        let clean = run_abort_disarm_sequence(
            &mut ctx,
            false,
            &flag,
            |(), _| Ok(()),
            |()| Ok(()),
            |()| Ok(ok_status()),
        );
        assert_eq!(clean.phase, LiveJobPhase::Aborted);
        assert!(clean.retract_completed);
        assert!(clean.disarm_confirmed);
        assert!(clean.error_detail.is_none());

        // 2. Second Stop during retract -> Faulted (not masked as clean Aborted).
        let flag2 = Arc::new(AtomicBool::new(false));
        let second_stop = run_abort_disarm_sequence(
            &mut ctx,
            false,
            &flag2,
            |(), f| {
                f.store(true, Ordering::SeqCst);
                Ok(())
            },
            |()| Ok(()),
            |()| Ok(ok_status()),
        );
        assert_eq!(second_stop.phase, LiveJobPhase::Faulted);
        assert!(!second_stop.retract_completed);
        assert!(second_stop.disarm_confirmed);
        assert!(second_stop
            .error_detail
            .as_deref()
            .is_some_and(|e| e.contains("second Stop")));

        // 3. Retract I/O error -> Faulted with explicit retract error.
        let flag3 = Arc::new(AtomicBool::new(false));
        let retract_err = run_abort_disarm_sequence(
            &mut ctx,
            false,
            &flag3,
            |(), _| Err(ProtocolError::Io("usb write failed".to_owned())),
            |()| Ok(()),
            |()| Ok(ok_status()),
        );
        assert_eq!(retract_err.phase, LiveJobPhase::Faulted);
        assert!(!retract_err.retract_completed);
        assert!(retract_err
            .error_detail
            .as_deref()
            .is_some_and(|e| e.contains("dégagement Z")));

        // 4. Disarm 0xC0 error -> Faulted with explicit disarm error.
        let flag4 = Arc::new(AtomicBool::new(false));
        let disarm_err = run_abort_disarm_sequence(
            &mut ctx,
            false,
            &flag4,
            |(), _| Ok(()),
            |()| Err(ProtocolError::Io("0xC0 timeout".to_owned())),
            |()| Ok(ok_status()),
        );
        assert_eq!(disarm_err.phase, LiveJobPhase::Faulted);
        assert!(disarm_err.retract_completed);
        assert!(!disarm_err.disarm_confirmed);
        assert!(disarm_err
            .error_detail
            .as_deref()
            .is_some_and(|e| e.contains("0xC0")));

        // 5. Hardware IN4 fault -> skips retract cleanly, runs disarm, reports Faulted.
        let mut retract_called = false;
        let mut raw_in4 = [0_u8; 50];
        raw_in4[0] = 222;
        raw_in4[1] = input_bits::IN4_STOP;
        let st_in4 = V2xxStatus50::decode(&raw_in4).expect("valid IN4 ST50");
        let in4_res = run_abort_disarm_sequence(
            &mut ctx,
            true,
            &flag4,
            |(), _| {
                retract_called = true;
                Ok(())
            },
            |()| Ok(()),
            |()| Ok(st_in4),
        );
        assert!(!retract_called, "IN4 fault must never run SafeZ retract");
        assert_eq!(in4_res.phase, LiveJobPhase::Faulted);
        assert!(in4_res.disarm_confirmed);
    }

    #[test]
    fn live_override_and_auxiliary_retract_respect_slow_profile_ceiling() {
        use crate::live_dry_run::{bounded_auxiliary_speed_mm_s, effective_live_feed_mm_s};

        // Slow 5.0 mm/s profile at 150% override MUST stay capped at 5.0 mm/s (`AUD-108`)!
        assert!((effective_live_feed_mm_s(5.0, 150, 5.0) - 5.0).abs() < 1e-6);
        // Workshop 90 mm/s profile allows 20 mm/s * 150% = 30 mm/s cleanly.
        assert!((effective_live_feed_mm_s(20.0, 150, 90.0) - 30.0).abs() < 1e-6);
        // Auxiliary SafeZ retract respects slow 5.0 mm/s Z profile (never jumps to 20 mm/s!).
        assert!((bounded_auxiliary_speed_mm_s(20.0, 5.0) - 5.0).abs() < 1e-6);
        // Workshop Z profile (40 mm/s) preserves nominal 20 mm/s SafeZ retract.
        assert!((bounded_auxiliary_speed_mm_s(20.0, 40.0) - 20.0).abs() < 1e-6);
    }
}
