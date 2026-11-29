//! Offline CLI entry point for FabSBP inspection and future supervised hardware harnesses.

use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use fabsbp_daemon::MachineDaemon;
use fabsbp_profile::{parse_profile_toml, validate_profile};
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
}

#[derive(Debug, Subcommand)]
enum ProfileCommand {
    /// Valide la syntaxe, les bornes et la cohérence d'un fichier `MachineProfile` TOML.
    Validate {
        /// Chemin vers le fichier `.toml` du profil machine.
        path: PathBuf,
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
        } => {
            let content = match fs::read_to_string(&path) {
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
    }
}
