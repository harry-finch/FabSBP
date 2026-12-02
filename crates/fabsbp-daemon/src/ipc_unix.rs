//! Local Unix Domain Socket NDJSON IPC server and client (`ADR-0001`, `M9.1` / `R-011`).
//!
//! Strictly local-only (permissions `0600`), zero TCP ports, zero UI dependencies.
//! Survives UI crashes or window closes so a restarted Tauri v2 window can reconnect
//! transparently to the same running `fabsbp-daemon` process.

use crate::{
    DaemonError, DaemonRequest, DaemonRequestEnvelope, DaemonResponse, MachineDaemon,
    IPC_PROTOCOL_VERSION,
};
use fabsbp_protocol::ControllerTransport;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Default short Unix socket path (kept well below macOS `sun_path` 104-byte limit).
pub fn default_socket_path() -> PathBuf {
    let user = std::env::var("USER").unwrap_or_else(|_| "user".to_owned());
    let clean_user: String = user
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .take(24)
        .collect();
    std::env::temp_dir().join(format!("fabsbp-daemon-{clean_user}.sock"))
}

/// Sends one versioned NDJSON request to a running `fabsbp-daemon` over a Unix socket.
pub fn send_unix_request(
    socket_path: &Path,
    envelope: &DaemonRequestEnvelope,
) -> Result<DaemonResponse, DaemonError> {
    let mut stream = UnixStream::connect(socket_path)
        .map_err(|e| DaemonError::Ipc(format!("connexion socket démon impossible : {e}")))?;
    let timeout = Some(Duration::from_secs(2));
    let _ = stream.set_read_timeout(timeout);
    let _ = stream.set_write_timeout(timeout);

    let mut line = serde_json::to_string(envelope)
        .map_err(|e| DaemonError::Ipc(format!("sérialisation requête IPC : {e}")))?;
    line.push('\n');
    stream
        .write_all(line.as_bytes())
        .map_err(|e| DaemonError::Ipc(format!("écriture IPC : {e}")))?;
    stream
        .flush()
        .map_err(|e| DaemonError::Ipc(format!("flush IPC : {e}")))?;

    let mut reader = BufReader::new(stream);
    let mut resp_line = String::new();
    let n = reader
        .read_line(&mut resp_line)
        .map_err(|e| DaemonError::Ipc(format!("lecture réponse IPC : {e}")))?;
    if n == 0 {
        return Err(DaemonError::Ipc(
            "le démon a fermé la connexion sans réponse".to_owned(),
        ));
    }

    serde_json::from_str::<DaemonResponse>(resp_line.trim())
        .map_err(|e| DaemonError::Ipc(format!("réponse JSON IPC invalide : {e}")))
}

/// Checks whether a `fabsbp-daemon` is already responsive on `socket_path`.
pub fn ping_unix_daemon(socket_path: &Path) -> Result<DaemonResponse, DaemonError> {
    let req = DaemonRequestEnvelope {
        protocol_version: IPC_PROTOCOL_VERSION,
        request_id: 0,
        payload: DaemonRequest::Ping,
    };
    send_unix_request(socket_path, &req)
}

/// Binds a `0600` Unix Domain Socket and serves NDJSON requests until `stop_flag` is set.
pub fn serve_unix_socket<T: ControllerTransport + Send + 'static>(
    socket_path: &Path,
    daemon: &Arc<Mutex<MachineDaemon<T>>>,
    stop_flag: &Arc<AtomicBool>,
) -> Result<(), DaemonError> {
    if socket_path.exists() {
        if ping_unix_daemon(socket_path).is_ok() {
            return Err(DaemonError::Ipc(format!(
                "un démon fabsbp-daemon écoute déjà sur {}",
                socket_path.display()
            )));
        }
        let _ = fs::remove_file(socket_path);
    }

    if let Some(parent) = socket_path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|e| DaemonError::Ipc(format!("création dossier socket : {e}")))?;
        }
    }

    let listener = UnixListener::bind(socket_path).map_err(|e| {
        DaemonError::Ipc(format!("bind Unix socket {} : {e}", socket_path.display()))
    })?;
    fs::set_permissions(socket_path, fs::Permissions::from_mode(0o600))
        .map_err(|e| DaemonError::Ipc(format!("chmod 0600 socket : {e}")))?;
    listener
        .set_nonblocking(true)
        .map_err(|e| DaemonError::Ipc(format!("socket non-bloquant : {e}")))?;

    tracing::info!(path = %socket_path.display(), "fabsbp-daemon IPC Unix prêt (mode 0600)");

    while !stop_flag.load(Ordering::Relaxed) {
        match listener.accept() {
            Ok((stream, _addr)) => {
                handle_client_stream(stream, daemon, stop_flag);
            }
            Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(25));
            }
            Err(err) => {
                tracing::warn!(error = %err, "erreur acceptation client IPC");
                std::thread::sleep(Duration::from_millis(50));
            }
        }
    }

    let _ = fs::remove_file(socket_path);
    Ok(())
}

fn handle_client_stream<T: ControllerTransport>(
    stream: UnixStream,
    daemon: &Arc<Mutex<MachineDaemon<T>>>,
    stop_flag: &Arc<AtomicBool>,
) {
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));

    let Ok(mut writer) = stream.try_clone() else {
        return;
    };
    let mut reader = BufReader::new(stream);
    let mut line = String::new();

    loop {
        line.clear();
        let Ok(bytes) = reader.read_line(&mut line) else {
            break;
        };
        if bytes == 0 {
            break;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }

        let response = match serde_json::from_str::<DaemonRequestEnvelope>(trimmed) {
            Ok(envelope) => {
                let mut guard = daemon
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                let should_stop = matches!(envelope.payload, DaemonRequest::ShutdownIfIdle)
                    && guard.is_idle_for_shutdown();
                let resp = match guard.handle_request(&envelope) {
                    Ok(ok) => ok,
                    Err(err) => DaemonResponse::Error {
                        code: "DAEMON_ERROR".to_owned(),
                        message: err.to_string(),
                    },
                };
                if should_stop {
                    stop_flag.store(true, Ordering::Relaxed);
                }
                resp
            }
            Err(err) => DaemonResponse::Error {
                code: "INVALID_JSON".to_owned(),
                message: format!("requête NDJSON invalide : {err}"),
            },
        };

        if let Ok(mut encoded) = serde_json::to_string(&response) {
            encoded.push('\n');
            if writer.write_all(encoded.as_bytes()).is_err() || writer.flush().is_err() {
                break;
            }
        }
    }
}
