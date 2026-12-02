//! Thin Tauri v2 desktop bridge for FabSBP (`M9.1` / `R-011`, `ADR-0001`).
//!
//! This process NEVER owns the motion engine or direct USB hardware access.
//! Instead, it ensures the isolated `fabsbp-daemon` child process is running on the
//! local `0600` Unix socket and forwards strictly typed `DaemonRequest` / `DaemonResponse`
//! NDJSON envelopes on behalf of the Svelte 5 frontend.

use fabsbp_daemon::{
    DaemonRequest, DaemonRequestEnvelope, DaemonResponse, DaemonSnapshot, IPC_PROTOCOL_VERSION,
};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
use tauri::State;

struct BridgeState {
    socket_path: PathBuf,
    next_request_id: AtomicU64,
}

impl BridgeState {
    fn new() -> Self {
        #[cfg(unix)]
        let socket_path = fabsbp_daemon::ipc_unix::default_socket_path();
        #[cfg(not(unix))]
        let socket_path = PathBuf::from("fabsbp-daemon.pipe");

        Self {
            socket_path,
            next_request_id: AtomicU64::new(1),
        }
    }

    fn next_id(&self) -> u64 {
        self.next_request_id.fetch_add(1, Ordering::Relaxed)
    }
}

fn find_daemon_binary() -> Option<PathBuf> {
    if let Ok(explicit) = std::env::var("FABSBP_DAEMON_BIN") {
        let p = PathBuf::from(explicit);
        if p.is_file() {
            return Some(p);
        }
    }

    // 1. Sibling of current executable (bundled app or target/debug).
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let sibling = dir.join("fabsbp-daemon");
            if sibling.is_file() {
                return Some(sibling);
            }
        }
    }

    // 2. Workspace target/debug or target/release during macOS development.
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    if let Some(repo_root) = manifest_dir.parent().and_then(Path::parent) {
        for profile in ["debug", "release"] {
            let candidate = repo_root
                .join("target")
                .join(profile)
                .join("fabsbp-daemon");
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }

    None
}

#[cfg(unix)]
fn ensure_daemon_running(socket_path: &Path) -> Result<(), String> {
    if fabsbp_daemon::ipc_unix::ping_unix_daemon(socket_path).is_ok() {
        return Ok(());
    }

    let bin = find_daemon_binary().ok_or_else(|| {
        "binaire fabsbp-daemon introuvable (exécuter `cargo build -p fabsbp-daemon` ou définir FABSBP_DAEMON_BIN)".to_owned()
    })?;

    // Spawn `fabsbp-daemon` as an independent process so it survives UI close or crash (ADR-0001).
    let _child = Command::new(&bin)
        .arg("--socket")
        .arg(socket_path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("impossible de lancer {} : {e}", bin.display()))?;

    for _ in 0..40 {
        if fabsbp_daemon::ipc_unix::ping_unix_daemon(socket_path).is_ok() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(50));
    }

    Err(format!(
        "fabsbp-daemon lancé ({}) mais socket {} injoignable après 2 s",
        bin.display(),
        socket_path.display()
    ))
}

#[cfg(unix)]
fn send_to_daemon(
    state: &BridgeState,
    payload: DaemonRequest,
) -> Result<DaemonResponse, String> {
    ensure_daemon_running(&state.socket_path)?;
    let envelope = DaemonRequestEnvelope {
        protocol_version: IPC_PROTOCOL_VERSION,
        request_id: state.next_id(),
        payload,
    };
    fabsbp_daemon::ipc_unix::send_unix_request(&state.socket_path, &envelope)
        .map_err(|e| e.to_string())
}

#[cfg(not(unix))]
fn send_to_daemon(
    _state: &BridgeState,
    _payload: DaemonRequest,
) -> Result<DaemonResponse, String> {
    Err("IPC Named Pipe Windows non encore activé en M9.1 (cible macOS v1)".to_owned())
}

#[tauri::command]
fn daemon_ping(state: State<'_, BridgeState>) -> Result<DaemonResponse, String> {
    send_to_daemon(&state, DaemonRequest::Ping)
}

#[tauri::command]
fn daemon_snapshot(state: State<'_, BridgeState>) -> Result<DaemonSnapshot, String> {
    match send_to_daemon(&state, DaemonRequest::GetSnapshot)? {
        DaemonResponse::Snapshot(snap) => Ok(*snap),
        DaemonResponse::Error { message, .. } => Err(message),
        other => Err(format!("réponse IPC inattendue : {other:?}")),
    }
}

#[tauri::command]
fn daemon_heartbeat(state: State<'_, BridgeState>) -> Result<DaemonResponse, String> {
    send_to_daemon(&state, DaemonRequest::ClientHeartbeat)
}

#[tauri::command]
fn daemon_window_blur(state: State<'_, BridgeState>) -> Result<DaemonResponse, String> {
    send_to_daemon(&state, DaemonRequest::WindowBlurStopJog)
}

#[tauri::command]
fn daemon_shutdown_if_idle(state: State<'_, BridgeState>) -> Result<DaemonResponse, String> {
    send_to_daemon(&state, DaemonRequest::ShutdownIfIdle)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let bridge = BridgeState::new();
    #[cfg(unix)]
    {
        // Best-effort auto-start of isolated daemon at startup (non-blocking if machine is off).
        let _ = ensure_daemon_running(&bridge.socket_path);
    }

    tauri::Builder::default()
        .manage(bridge)
        .invoke_handler(tauri::generate_handler![
            daemon_ping,
            daemon_snapshot,
            daemon_heartbeat,
            daemon_window_blur,
            daemon_shutdown_if_idle,
        ])
        .run(tauri::generate_context!())
        .expect("erreur lors du lancement de l'application bureau FabSBP");
}
