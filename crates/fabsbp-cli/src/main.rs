//! Offline CLI entry point for FabSBP inspection and future supervised hardware harnesses.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use fabsbp_daemon::MachineDaemon;
use fabsbp_profile::{parse_profile_toml, validate_profile};
use fabsbp_protocol::pcap::replay_capture_file;
use fabsbp_sbp::compile_sbp;
use tracing_subscriber::EnvFilter;

#[derive(Debug, Parser)]
#[command(
    name = "fabsbp",
    version,
    about = "FabSBP — outils hors ligne et harnais supervisé ShopBot V2xx"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Affiche l'état du socle démon hors ligne (niveau d'autorité et transport).
    Info {
        /// Sortie au format JSON structuré.
        #[arg(long)]
        json: bool,
    },
    /// Inspecte et valide un profil machine TOML hors ligne (`M7A`).
    Profile {
        #[command(subcommand)]
        action: ProfileCommand,
    },
    /// Analyse et compile un fichier OpenSBP (`.sbp`) hors ligne (`M5`).
    Sbp {
        #[command(subcommand)]
        action: SbpCommand,
    },
    /// Rejoue et vérifie une capture passive USBPcap hors ligne (`M3.2`).
    Protocol {
        #[command(subcommand)]
        action: ProtocolCommand,
    },
}

#[derive(Debug, Subcommand)]
enum ProtocolCommand {
    /// Décode et vérifie toutes les trames V2xx (COM6) et Modbus RTU (COM7) d'une capture `.pcapng`.
    Replay {
        /// Chemin vers la capture `.pcap` ou `.pcapng`.
        path: PathBuf,
        /// Sortie structurée au format JSON.
        #[arg(long)]
        json: bool,
    },
}

#[derive(Debug, Subcommand)]
enum ProfileCommand {
    /// Valide la syntaxe, les bornes et la cohérence d'un fichier `MachineProfile` TOML.
    Validate {
        /// Chemin vers le fichier `.toml` du profil machine.
        path: PathBuf,
    },
}

#[derive(Debug, Subcommand)]
enum SbpCommand {
    /// Compile un `.sbp` en `ExecutionPlan` et affiche son résumé, ses bornes XYZ et diagnostics.
    Inspect {
        /// Chemin vers le fichier `.sbp`.
        path: PathBuf,
        /// Sortie complète du plan au format JSON.
        #[arg(long)]
        json: bool,
    },
}

fn init_tracing() {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(true)
        .with_writer(std::io::stderr)
        .init();
}

fn run_profile_validate(path: &PathBuf) -> ExitCode {
    let content = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(err) => {
            eprintln!("Impossible de lire {} : {err}", path.display());
            return ExitCode::FAILURE;
        }
    };
    let profile = match parse_profile_toml(&content) {
        Ok(p) => p,
        Err(err) => {
            eprintln!("Profil TOML invalide ({}) : {err}", path.display());
            return ExitCode::FAILURE;
        }
    };
    let report = validate_profile(&profile);
    println!(
        "Profil      : {} ({}, rev {})",
        profile.name, profile.id, profile.revision
    );
    println!("Cycle       : {:?}", profile.lifecycle);
    println!(
        "Fins de course : X={} Y={} Z={}",
        profile.workshop.homing.x_has_switch,
        profile.workshop.homing.y_has_switch,
        profile.workshop.homing.z_has_switch
    );
    println!(
        "Champs provisoires (placeholder) : {}",
        report.placeholder_fields.len()
    );
    for field in &report.placeholder_fields {
        println!("  - [placeholder] {field}");
    }
    if report.is_valid() {
        println!("Validation  : OK");
        ExitCode::SUCCESS
    } else {
        eprintln!("Validation  : ÉCHEC ({} erreur(s))", report.errors.len());
        for diag in &report.errors {
            eprintln!("  - [{}] {} : {}", diag.code, diag.field, diag.message);
        }
        ExitCode::FAILURE
    }
}

fn run_sbp_inspect(path: &PathBuf, json: bool) -> ExitCode {
    let content = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(err) => {
            eprintln!("Impossible de lire {} : {err}", path.display());
            return ExitCode::FAILURE;
        }
    };
    let display_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("job.sbp");

    match compile_sbp(display_name, &content) {
        Ok(plan) => {
            if json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&plan).expect("plan JSON serialization")
                );
                return ExitCode::SUCCESS;
            }
            println!("Fichier        : {}", plan.source_file);
            println!("Compilateur    : {}", plan.compiler_version);
            println!("SHA-256 source : {}", plan.source_sha256);
            println!("SHA-256 plan   : {}", plan.plan_sha256);
            if let Some(surface) = plan.metadata_hints.declared_z_surface {
                println!("Origine Z décl.: {surface:?}");
            }
            if let Some(safe_z) = plan.metadata_hints.declared_safe_z_mm {
                println!("Safe Z déclaré : {safe_z:.2} mm");
            }
            if let Some(thickness) = plan.metadata_hints.declared_material_thickness_mm {
                println!("Épaisseur brut : {thickness:.2} mm");
            }
            if let Some(tool) = plan.metadata_hints.declared_tool_number {
                println!("Outil déclaré  : T{tool}");
            }
            println!(
                "Événements     : {} (linéaires={}, rapides={}, arcs={}, broche={}, sorties={}, pauses={}, hooks C*={})",
                plan.summary.total_events,
                plan.summary.linear_moves,
                plan.summary.rapid_moves,
                plan.summary.arc_moves,
                plan.summary.spindle_intents,
                plan.summary.output_intents,
                plan.summary.pauses,
                plan.summary.setup_hooks,
            );
            if let Some(bounds) = plan.bounds_mm {
                println!(
                    "Bornes XYZ (mm): X=[{:.2}, {:.2}]  Y=[{:.2}, {:.2}]  Z=[{:.2}, {:.2}]",
                    bounds.min.x,
                    bounds.max.x,
                    bounds.min.y,
                    bounds.max.y,
                    bounds.min.z,
                    bounds.max.z
                );
            } else {
                println!("Bornes XYZ (mm): aucun mouvement");
            }
            if !plan.warnings.is_empty() {
                println!("Avertissements : {}", plan.warnings.len());
                for w in &plan.warnings {
                    println!("  - [{}] ligne {} : {}", w.code, w.line, w.message);
                }
            }
            ExitCode::SUCCESS
        }
        Err(failure) => {
            eprintln!(
                "Compilation refusée pour {} ({} erreur(s)) :",
                path.display(),
                failure.errors.len()
            );
            for err in &failure.errors {
                eprintln!("  - {err}");
            }
            ExitCode::FAILURE
        }
    }
}

fn run_protocol_replay(path: &Path, json: bool) -> ExitCode {
    match replay_capture_file(path) {
        Ok(report) => {
            if json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&report).expect("replay report JSON")
                );
                return ExitCode::SUCCESS;
            }
            println!("Capture        : {}", path.display());
            println!(
                "Paquets USB    : {} ({:.1} s)",
                report.total_usb_packets, report.duration_s
            );
            println!(
                "COM6 V2xx      : {} ctrl, {} ST50, {} identités, {} blocs vérifiés, {} ACK6, {} flux pas décodés",
                report.v2xx_control_commands,
                report.v2xx_status50_frames,
                report.v2xx_identity_frames,
                report.v2xx_motion_blocks_verified,
                report.v2xx_motion_acks,
                report.v2xx_motion_runs_decoded
            );
            if let Some(id) = &report.v2xx_identity_ascii {
                println!("Identité carte : {id}");
            }
            if let Some([x, y, z]) = report.v2xx_last_xyz_steps {
                println!(
                    "Dernier XYZ    : ({x}, {y}, {z}) pas -> ({:.2}, {:.2}, {:.2}) mm",
                    f64::from(x) / 72.183_661,
                    f64::from(y) / 72.183_661,
                    f64::from(z) / 90.229_567
                );
            }
            if report.spindle_modbus_frames_verified > 0 {
                println!(
                    "COM7 Broche    : {} trames Modbus RTU vérifiées (CRC-16 OK), dernier RPM = {:?}",
                    report.spindle_modbus_frames_verified, report.spindle_last_rpm
                );
            }
            println!("Verdict rejeu  : OK (0 erreur de somme de contrôle ou d'opcode)");
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("Échec du rejeu pour {} : {err}", path.display());
            ExitCode::FAILURE
        }
    }
}

fn main() -> ExitCode {
    init_tracing();
    let cli = Cli::parse();

    match cli.command {
        Command::Info { json } => {
            let daemon = MachineDaemon::new_offline();
            let snapshot = daemon.snapshot();
            if json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&snapshot).expect("snapshot serialization")
                );
            } else {
                println!("FabSBP CLI {}", env!("CARGO_PKG_VERSION"));
                println!("Autorité matérielle : {:?}", snapshot.authority);
                println!("Transport actif     : {}", snapshot.transport_name);
                println!("Protocole IPC       : v{}", snapshot.protocol_version);
                println!(
                    "Prêt à usiner       : {}",
                    snapshot.job_setup_state.is_ready()
                );
            }
            ExitCode::SUCCESS
        }
        Command::Profile {
            action: ProfileCommand::Validate { path },
        } => run_profile_validate(&path),
        Command::Sbp {
            action: SbpCommand::Inspect { path, json },
        } => run_sbp_inspect(&path, json),
        Command::Protocol {
            action: ProtocolCommand::Replay { path, json },
        } => run_protocol_replay(&path, json),
    }
}
