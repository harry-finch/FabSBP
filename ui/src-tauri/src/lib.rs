//! Thin Tauri v2 desktop bridge for FabSBP (`M9.1` / `M9.2`, `ADR-0001`).
//!
//! This process NEVER owns the motion engine or direct USB hardware access.
//! Instead, it ensures the isolated `fabsbp-daemon` child process is running on the
//! local `0600` Unix socket and forwards strictly typed `DaemonRequest` / `DaemonResponse`
//! NDJSON envelopes on behalf of the Svelte 5 frontend.

use fabsbp_daemon::preview::JobPreviewDto;
use fabsbp_daemon::{
    DaemonRequest, DaemonRequestEnvelope, DaemonResponse, DaemonSnapshot, IPC_PROTOCOL_VERSION,
};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
use tauri::State;
use tauri_plugin_dialog::DialogExt;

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

#[derive(Debug, Clone, Serialize)]
struct WorkshopFixtureInfo {
    name: String,
    path: String,
}

fn repo_root_dir() -> Option<PathBuf> {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    manifest_dir
        .parent()
        .and_then(Path::parent)
        .map(Path::to_path_buf)
}

fn find_daemon_binary() -> Option<PathBuf> {
    if let Ok(explicit) = std::env::var("FABSBP_DAEMON_BIN") {
        let p = PathBuf::from(explicit);
        if p.is_file() {
            return Some(p);
        }
    }

    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let sibling = dir.join("fabsbp-daemon");
            if sibling.is_file() {
                return Some(sibling);
            }
        }
    }

    if let Some(repo_root) = repo_root_dir() {
        for profile in ["debug", "release"] {
            let candidate = repo_root.join("target").join(profile).join("fabsbp-daemon");
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }

    None
}

#[cfg(unix)]
fn check_existing_daemon_ping(socket_path: &Path) -> Result<bool, String> {
    match fabsbp_daemon::ipc_unix::ping_unix_daemon(socket_path) {
        Ok(DaemonResponse::Pong {
            protocol_version, ..
        }) if protocol_version == IPC_PROTOCOL_VERSION => Ok(true),
        Ok(DaemonResponse::Pong {
            protocol_version, ..
        }) => Err(format!(
            "démon fabsbp-daemon déjà actif avec protocole IPC v{protocol_version} (interface bureau en v{IPC_PROTOCOL_VERSION}) — terminez la tâche en cours puis redémarrez le démon"
        )),
        Ok(DaemonResponse::Error { code, message })
            if code == "UNSUPPORTED_PROTOCOL_VERSION"
                || (code == "DAEMON_ERROR" && message.contains("version de protocole IPC")) =>
        {
            Err(format!(
                "incompatibilité de version IPC avec le démon actif ({message}) — terminez la tâche en cours puis redémarrez le démon"
            ))
        }
        Ok(_) | Err(_) => Ok(false),
    }
}

#[cfg(unix)]
fn ensure_daemon_running(socket_path: &Path) -> Result<(), String> {
    use fabsbp_daemon::ipc_unix::{probe_unix_socket, UnixSocketProbe};

    if check_existing_daemon_ping(socket_path)? {
        return Ok(());
    }

    match probe_unix_socket(socket_path) {
        UnixSocketProbe::Active => {
            // Daemon is already listening and momentarily busy; never spawn a duplicate daemon
            // and never kill an active daemon automatically (`INT-AUDIT-02.4`).
            for _ in 0..20 {
                std::thread::sleep(Duration::from_millis(100));
                if check_existing_daemon_ping(socket_path)? {
                    return Ok(());
                }
            }
            return Err(format!(
                "fabsbp-daemon écoute déjà sur {} mais ne répond pas au ping v{IPC_PROTOCOL_VERSION} après 2 s",
                socket_path.display()
            ));
        }
        UnixSocketProbe::UnsafeOrError(msg) => return Err(msg),
        UnixSocketProbe::Missing | UnixSocketProbe::Stale => {}
    }

    let bin = find_daemon_binary().ok_or_else(|| {
        "binaire fabsbp-daemon introuvable (exécuter `cargo build -p fabsbp-daemon` ou définir FABSBP_DAEMON_BIN)".to_owned()
    })?;

    let _child = Command::new(&bin)
        .arg("--socket")
        .arg(socket_path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("impossible de lancer {} : {e}", bin.display()))?;

    for _ in 0..40 {
        if check_existing_daemon_ping(socket_path)? {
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
fn send_to_daemon(state: &BridgeState, payload: DaemonRequest) -> Result<DaemonResponse, String> {
    // Priority Stop/Abort/Blur bypasses `ensure_daemon_running` (`ping` waits on the daemon mutex!)
    // so an ongoing slow `.sbp` import NEVER delays delivering Stop to the lock-free fast-path (`AUD-102`).
    let is_priority_stop = matches!(
        payload,
        DaemonRequest::LiveStopMotion
            | DaemonRequest::SimAbortJob
            | DaemonRequest::WindowBlurStopJog
    );
    if !is_priority_stop {
        ensure_daemon_running(&state.socket_path)?;
    }
    let envelope = DaemonRequestEnvelope {
        protocol_version: IPC_PROTOCOL_VERSION,
        request_id: state.next_id(),
        payload,
    };
    fabsbp_daemon::ipc_unix::send_unix_request(&state.socket_path, &envelope)
        .map_err(|e| e.to_string())
}

#[cfg(not(unix))]
fn send_to_daemon(_state: &BridgeState, _payload: DaemonRequest) -> Result<DaemonResponse, String> {
    Err("IPC Named Pipe Windows non encore activé en M9.2 (cible macOS v1)".to_owned())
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
fn daemon_get_preview(state: State<'_, BridgeState>) -> Result<Option<JobPreviewDto>, String> {
    match send_to_daemon(&state, DaemonRequest::GetJobPreview)? {
        DaemonResponse::JobPreview(preview) => Ok(*preview),
        DaemonResponse::Error { message, .. } => Err(message),
        other => Err(format!("réponse IPC inattendue : {other:?}")),
    }
}

#[tauri::command]
fn daemon_request(
    state: State<'_, BridgeState>,
    payload: DaemonRequest,
) -> Result<DaemonResponse, String> {
    let resp = send_to_daemon(&state, payload)?;
    if let DaemonResponse::Error { message, .. } = resp {
        return Err(message);
    }
    Ok(resp)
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

#[tauri::command]
async fn pick_sbp_file(app: tauri::AppHandle) -> Result<Option<String>, String> {
    let mut builder = app
        .dialog()
        .file()
        .set_title("Ouvrir un fichier OpenSBP (.sbp)")
        .add_filter("Fichiers OpenSBP", &["sbp", "SBP"]);

    if let Some(root) = repo_root_dir() {
        let atelier = root.join("tests/fixtures/sbp/atelier");
        if atelier.is_dir() {
            builder = builder.set_directory(atelier);
        }
    }

    let picked = builder.blocking_pick_file();
    Ok(picked
        .and_then(|fp| fp.into_path().ok())
        .map(|p| p.to_string_lossy().into_owned()))
}

#[tauri::command]
fn list_workshop_fixtures() -> Vec<WorkshopFixtureInfo> {
    let Some(root) = repo_root_dir() else {
        return Vec::new();
    };
    let dir = root.join("tests/fixtures/sbp/atelier");
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut items = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("sbp"))
        {
            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                items.push(WorkshopFixtureInfo {
                    name: name.to_owned(),
                    path: path.to_string_lossy().into_owned(),
                });
            }
        }
    }
    items.sort_by(|a, b| a.name.cmp(&b.name));
    items
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let bridge = BridgeState::new();
    #[cfg(unix)]
    {
        let _ = ensure_daemon_running(&bridge.socket_path);
    }

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(bridge)
        .invoke_handler(tauri::generate_handler![
            daemon_ping,
            daemon_snapshot,
            daemon_get_preview,
            daemon_request,
            daemon_heartbeat,
            daemon_window_blur,
            daemon_shutdown_if_idle,
            pick_sbp_file,
            list_workshop_fixtures,
        ])
        .run(tauri::generate_context!())
        .expect("erreur lors du lancement de l'application bureau FabSBP");
}
