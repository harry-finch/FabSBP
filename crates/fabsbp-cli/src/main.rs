//! Offline CLI entry point for FabSBP inspection and future supervised hardware harnesses.

use clap::{Parser, Subcommand};
use fabsbp_daemon::MachineDaemon;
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
}

fn init_tracing() {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(true)
        .with_writer(std::io::stderr)
        .init();
}

fn main() {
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
        }
    }
}
