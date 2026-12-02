//! Standalone `fabsbp-daemon` process (`ADR-0001`, `M9.1` / `R-011`).
//!
//! Runs strictly isolated from any GUI WebView process and exposes the versioned
//! NDJSON IPC contract over a `0600` local Unix Domain Socket (`LEVEL 0 — OFFLINE ONLY`
//! until higher hardware authority is explicitly unlocked in later milestones).

use fabsbp_daemon::MachineDaemon;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use tracing_subscriber::EnvFilter;

fn parse_socket_arg() -> PathBuf {
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--socket" {
            if let Some(val) = args.next() {
                return PathBuf::from(val);
            }
        }
    }
    #[cfg(unix)]
    {
        fabsbp_daemon::ipc_unix::default_socket_path()
    }
    #[cfg(not(unix))]
    {
        PathBuf::from("fabsbp-daemon.pipe")
    }
}

fn main() -> ExitCode {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(true)
        .with_writer(std::io::stderr)
        .init();

    #[cfg(unix)]
    {
        let socket_path = parse_socket_arg();
        let daemon = Arc::new(Mutex::new(MachineDaemon::new_offline()));
        let stop_flag = Arc::new(AtomicBool::new(false));
        match fabsbp_daemon::ipc_unix::serve_unix_socket(&socket_path, &daemon, &stop_flag) {
            Ok(()) => ExitCode::SUCCESS,
            Err(err) => {
                eprintln!("fabsbp-daemon arrêté : {err}");
                ExitCode::FAILURE
            }
        }
    }

    #[cfg(not(unix))]
    {
        let _ = parse_socket_arg();
        eprintln!("Transport IPC Named Pipe Windows prévu après qualification macOS v1.");
        ExitCode::FAILURE
    }
}
