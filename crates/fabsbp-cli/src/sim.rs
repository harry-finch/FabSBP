//! Supervised offline CLI harness for `M8` (`R-010`) running on `FakeV2xxController`.

use clap::ValueEnum;
use fabsbp_core::{Point3Mm, ZEstablishmentMethod, ZReferenceSurface};
use fabsbp_daemon::engine::{EngineError, SimulationEngine};
use fabsbp_journal::FailureClass;
use fabsbp_profile::parse_profile_toml;
use fabsbp_protocol::fake::InjectedFault;
use fabsbp_sbp::{compile_sbp, format_duration_hms};
use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum CliFault {
    None,
    Disconnect,
    In4,
    Checksum,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum CliZSurface {
    Auto,
    StockTop,
    Spoilboard,
}

/// Options for `fabsbp sim run`.
#[allow(clippy::struct_excessive_bools)]
pub struct SimRunOptions {
    pub sbp_path: PathBuf,
    pub profile_path: PathBuf,
    pub work_x_mm: f64,
    pub work_y_mm: f64,
    pub z_surface: CliZSurface,
    pub override_pct: u16,
    pub pause_at_step: Option<usize>,
    pub jog_during_pause: bool,
    pub inject_fault: CliFault,
    pub fault_at_step: usize,
    pub journal_path: Option<PathBuf>,
    pub json: bool,
}

fn load_profile_and_plan(
    opts: &SimRunOptions,
) -> Result<
    (
        fabsbp_profile::MachineProfile,
        fabsbp_sbp::ExecutionPlan,
        String,
    ),
    String,
> {
    let profile_raw = fs::read_to_string(&opts.profile_path).map_err(|e| {
        format!(
            "Impossible de lire le profil {} : {e}",
            opts.profile_path.display()
        )
    })?;
    let profile = parse_profile_toml(&profile_raw).map_err(|e| format!("Profil invalide : {e}"))?;
    let sbp_raw = fs::read_to_string(&opts.sbp_path).map_err(|e| {
        format!(
            "Impossible de lire le fichier .sbp {} : {e}",
            opts.sbp_path.display()
        )
    })?;
    let display_name = opts
        .sbp_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("job.sbp")
        .to_owned();
    let plan = compile_sbp(&display_name, &sbp_raw)
        .map_err(|f| format!("Compilation .sbp refusée ({} erreur(s))", f.errors.len()))?;
    Ok((profile, plan, display_name))
}

pub fn run_sim(opts: &SimRunOptions) -> ExitCode {
    let (profile, plan, display_name) = match load_profile_and_plan(opts) {
        Ok(ok) => ok,
        Err(msg) => {
            eprintln!("{msg}");
            return ExitCode::FAILURE;
        }
    };

    let chosen_surface = match opts.z_surface {
        CliZSurface::Auto => plan
            .metadata_hints
            .declared_z_surface
            .unwrap_or(ZReferenceSurface::StockTop),
        CliZSurface::StockTop => ZReferenceSurface::StockTop,
        CliZSurface::Spoilboard => ZReferenceSurface::Spoilboard,
    };

    let mut engine = SimulationEngine::new(profile);
    if let Err(err) = engine.load_job("sim-cli-001", plan, opts.journal_path.as_deref()) {
        eprintln!("Chargement échoué : {err}");
        return ExitCode::FAILURE;
    }

    // Establish simulated trusted workshop setup.
    engine.simulate_machine_homing_xy();
    engine.set_work_origin_xy(Point3Mm {
        x: opts.work_x_mm,
        y: opts.work_y_mm,
        z: 0.0,
    });
    engine.set_z_reference(chosen_surface, ZEstablishmentMethod::MotorizedZPlate);
    engine.confirm_tool_and_fixture();

    let preflight = match engine.run_preflight(None) {
        Ok(rep) => rep,
        Err(err) => {
            eprintln!("Erreur prévol : {err}");
            return ExitCode::FAILURE;
        }
    };

    if !preflight.passed {
        if opts.json {
            println!(
                "{}",
                serde_json::to_string_pretty(&preflight).expect("preflight JSON")
            );
        } else {
            eprintln!("Prévol REFUSÉ (LEVEL 0 — simulation) :");
            for blocker in &preflight.blockers {
                eprintln!("  - {blocker}");
            }
        }
        return ExitCode::FAILURE;
    }

    if let Err(err) = engine.start_job(None) {
        eprintln!("Démarrage refusé : {err}");
        return ExitCode::FAILURE;
    }
    if opts.override_pct != 100 {
        let _ = engine.set_feed_override(opts.override_pct);
    }

    if !opts.json {
        println!(
            "Simulation M8 (LEVEL 0 — FakeV2xx) : {display_name} | X0={:.1} Y0={:.1} mm | Z={chosen_surface:?} | override={}%",
            opts.work_x_mm, opts.work_y_mm, opts.override_pct
        );
    }

    run_simulation_loop(&mut engine, opts)
}

fn run_simulation_loop(engine: &mut SimulationEngine, opts: &SimRunOptions) -> ExitCode {
    let mut executed_steps = 0_usize;
    let mut pause_done = false;
    let mut fault_injected = false;

    loop {
        if !pause_done && opts.pause_at_step == Some(executed_steps) {
            pause_done = true;
            if let Err(err) = run_pause_sequence(engine, opts.jog_during_pause, opts.json) {
                eprintln!("Erreur durant pause/reprise : {err}");
                return ExitCode::FAILURE;
            }
        }

        if !fault_injected
            && !matches!(opts.inject_fault, CliFault::None)
            && executed_steps == opts.fault_at_step
        {
            fault_injected = true;
            let fault = match opts.inject_fault {
                CliFault::None => InjectedFault::None,
                CliFault::Disconnect => InjectedFault::DisconnectOnNextTransfer,
                CliFault::In4 => InjectedFault::TriggerStopInputIn4,
                CliFault::Checksum => InjectedFault::CorruptNextAckChecksum,
            };
            if !opts.json {
                println!("  [panne injectée] {fault:?} à l'étape {executed_steps}");
            }
            engine.inject_fault(fault);
        }

        match engine.step_next_event() {
            Ok(Some(outcome)) => {
                executed_steps += 1;
                if outcome.lifecycle == fabsbp_core::ExecutionLifecycle::Completed {
                    break;
                }
                if outcome.lifecycle == fabsbp_core::ExecutionLifecycle::PauseConfirmed {
                    if !opts.json {
                        println!(
                            "  [pause programmée] ligne {} ({}) — reprise automatique en mode CLI",
                            outcome.source_line, outcome.note
                        );
                    }
                    if let Err(err) = engine.resume_job() {
                        eprintln!("Reprise après pause programmée échouée : {err}");
                        return ExitCode::FAILURE;
                    }
                }
            }
            Ok(None) => break,
            Err(err) => {
                return report_fault_and_recovery(engine, opts, &err);
            }
        }
    }

    let tel = engine.telemetry();
    if opts.json {
        println!(
            "{}",
            serde_json::to_string_pretty(&tel).expect("telemetry JSON")
        );
    } else {
        println!("--- Bilan simulation M8 ---");
        println!("État final        : {:?}", tel.lifecycle);
        println!(
            "Blocs V2xx        : {} tamponnés / {} confirmés (ST50)",
            tel.blocks_buffered_total, tel.blocks_confirmed_total
        );
        if let Some(pos) = tel.controller_state.reported_position_mm {
            println!(
                "Position ST50     : X={:.2}  Y={:.2}  Z={:.2} mm",
                pos.x, pos.y, pos.z
            );
        }
        if let Some(rpm) = tel.spindle_rpm_confirmed {
            println!("Broche COM7       : {rpm} tr/min confirmé (Modbus RTU)");
        }
        if let Some(eta) = &tel.eta {
            println!(
                "Progression / ETA : {:.1}% | prévu {} | override {}%",
                eta.progress_pct,
                format_duration_hms(eta.planned_total_s),
                eta.feed_override_pct
            );
        }
        if let Some(path) = &opts.journal_path {
            println!("Journal NDJSON    : {}", path.display());
        }
    }
    ExitCode::SUCCESS
}

fn run_pause_sequence(
    engine: &mut SimulationEngine,
    do_manual_jog: bool,
    json: bool,
) -> Result<(), EngineError> {
    engine.request_pause()?;
    if !json {
        println!("  [pause] PauseConfirmed atteinte (sorties coupées, jalon journalisé)");
    }
    if do_manual_jog {
        let pos = engine.manual_jog_while_paused(Point3Mm {
            x: 5.0,
            y: 5.0,
            z: 10.0,
        })?;
        let direct = engine.resume_job();
        if !json {
            println!(
                "  [jog en pause] déplacé à ({:.2}, {:.2}, {:.2}) mm ; reprise directe -> {:?}",
                pos.x, pos.y, pos.z, direct
            );
        }
        engine.prepare_reentry()?;
        if !json {
            println!("  [ré-entrée] séquence SafeZ -> XY -> Z vérifiée");
        }
    }
    engine.resume_job()?;
    if !json {
        println!("  [reprise] Running rétabli proprement");
    }
    Ok(())
}

fn report_fault_and_recovery(
    engine: &SimulationEngine,
    opts: &SimRunOptions,
    err: &EngineError,
) -> ExitCode {
    let tel = engine.telemetry();
    let failure_class = engine
        .last_fault_class()
        .unwrap_or(FailureClass::HostUsbDisconnect);
    let recovery = opts
        .journal_path
        .as_deref()
        .and_then(|p| engine.plan_recovery_from_disk(p, failure_class).ok());

    if opts.json {
        let payload = serde_json::json!({
            "error": err.to_string(),
            "telemetry": tel,
            "recovery_plan": recovery,
        });
        println!(
            "{}",
            serde_json::to_string_pretty(&payload).expect("fault JSON")
        );
    } else {
        println!("--- Panne interceptée (comportement attendu M8) ---");
        println!("Cause             : {err}");
        println!("État moteur       : {:?}", tel.lifecycle);
        println!(
            "Confiance XY      : {:?}",
            tel.machine_state.xy_work_origin_trust
        );
        println!(
            "Confiance Z       : {:?}",
            tel.machine_state.z_reference_trust
        );
        if let Some(plan) = recovery {
            println!("Stratégie reprise : {:?}", plan.strategy);
            println!(
                "Point de reprise  : {} (ligne {})",
                plan.resume_event_id, plan.resume_source_line
            );
            println!(
                "Vérifications op. : {} case(s) obligatoire(s), {} étape(s) de ré-entrée",
                plan.required_operator_checks.len(),
                plan.reentry_steps.len()
            );
        }
    }
    ExitCode::SUCCESS
}
