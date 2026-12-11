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
use std::io::{BufRead, BufReader, ErrorKind, Read, Write};
use std::os::unix::fs::{FileTypeExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Maximum concurrent local IPC client connections served simultaneously (`INT-AUDIT-02.4`).
const MAX_CONCURRENT_IPC_CLIENTS: usize = 8;

/// Maximum NDJSON request line accepted by the daemon (`1 MiB`, `AUD-013`).
pub const MAX_IPC_REQUEST_BYTES: usize = 1024 * 1024;
/// Maximum NDJSON response line accepted by IPC clients (`16 MiB`, accommodates large job previews).
pub const MAX_IPC_RESPONSE_BYTES: usize = 16 * 1024 * 1024;

/// Result of safely probing an existing Unix domain socket path without unlinking blindly (`AUD-013`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UnixSocketProbe {
    /// Path does not exist yet.
    Missing,
    /// A live daemon is actively listening on this socket.
    Active,
    /// Path is a Unix socket whose listener is gone (`ECONNREFUSED`) and may be safely unlinked.
    Stale,
    /// Path exists as a non-socket (symlink/regular file/dir) or returned an unexpected I/O error.
    UnsafeOrError(String),
}

/// Safely probes `socket_path` using `symlink_metadata` + non-destructive connect (`AUD-013`).
#[must_use]
pub fn probe_unix_socket(socket_path: &Path) -> UnixSocketProbe {
    let meta = match fs::symlink_metadata(socket_path) {
        Ok(m) => m,
        Err(err) if err.kind() == ErrorKind::NotFound => return UnixSocketProbe::Missing,
        Err(err) => {
            return UnixSocketProbe::UnsafeOrError(format!(
                "lecture métadonnées socket {} impossible : {err}",
                socket_path.display()
            ));
        }
    };
    if !meta.file_type().is_socket() {
        return UnixSocketProbe::UnsafeOrError(format!(
            "refus de supprimer {} : le chemin existe mais n'est pas un socket Unix",
            socket_path.display()
        ));
    }
    match UnixStream::connect(socket_path) {
        Ok(_) => UnixSocketProbe::Active,
        Err(err) if err.kind() == ErrorKind::ConnectionRefused => UnixSocketProbe::Stale,
        Err(err) => UnixSocketProbe::UnsafeOrError(format!(
            "sonde socket {} indéterminée (non supprimé) : {err}",
            socket_path.display()
        )),
    }
}

enum BoundedReadError {
    TooLarge { max_bytes: usize },
    Io(std::io::Error),
}

fn read_bounded_line<R: BufRead>(
    reader: &mut R,
    max_bytes: usize,
) -> Result<Option<String>, BoundedReadError> {
    let mut line = String::new();
    let limit = u64::try_from(max_bytes)
        .unwrap_or(u64::MAX)
        .saturating_add(1);
    let n = reader
        .by_ref()
        .take(limit)
        .read_line(&mut line)
        .map_err(BoundedReadError::Io)?;
    if n == 0 {
        return Ok(None);
    }
    if line.len() > max_bytes {
        return Err(BoundedReadError::TooLarge { max_bytes });
    }
    Ok(Some(line))
}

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
    let resp_line = match read_bounded_line(&mut reader, MAX_IPC_RESPONSE_BYTES) {
        Ok(Some(line)) => line,
        Ok(None) => {
            return Err(DaemonError::Ipc(
                "le démon a fermé la connexion sans réponse".to_owned(),
            ));
        }
        Err(BoundedReadError::TooLarge { max_bytes }) => {
            return Err(DaemonError::Ipc(format!(
                "réponse IPC trop volumineuse (> {max_bytes} octets)"
            )));
        }
        Err(BoundedReadError::Io(e)) => {
            return Err(DaemonError::Ipc(format!("lecture réponse IPC : {e}")));
        }
    };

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
    match probe_unix_socket(socket_path) {
        UnixSocketProbe::Missing => {}
        UnixSocketProbe::Active => {
            return Err(DaemonError::Ipc(format!(
                "un démon fabsbp-daemon écoute déjà sur {}",
                socket_path.display()
            )));
        }
        UnixSocketProbe::Stale => {
            fs::remove_file(socket_path).map_err(|e| {
                DaemonError::Ipc(format!(
                    "suppression socket orphelin {} impossible : {e}",
                    socket_path.display()
                ))
            })?;
        }
        UnixSocketProbe::UnsafeOrError(msg) => {
            return Err(DaemonError::Ipc(msg));
        }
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

    tracing::info!(path = %socket_path.display(), "fabsbp-daemon IPC Unix prêt (mode 0600, v{IPC_PROTOCOL_VERSION})");

    let stop_registry = {
        let mut guard = daemon
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let weak: std::sync::Weak<Mutex<dyn crate::remote_web::RemoteDaemonTarget>> =
            Arc::downgrade(daemon) as _;
        guard.bind_remote_self(weak);
        guard.live_stop_registry()
    };
    let active_clients = Arc::new(AtomicUsize::new(0));

    while !stop_flag.load(Ordering::Relaxed) {
        match listener.accept() {
            Ok((stream, _addr)) => {
                let prev = active_clients.fetch_add(1, Ordering::AcqRel);
                if prev >= MAX_CONCURRENT_IPC_CLIENTS {
                    active_clients.fetch_sub(1, Ordering::AcqRel);
                    let mut stream = stream;
                    let err_resp = DaemonResponse::Error {
                        code: "SERVER_BUSY".to_owned(),
                        message: "trop de connexions IPC simultanées".to_owned(),
                    };
                    if let Ok(mut encoded) = serde_json::to_string(&err_resp) {
                        encoded.push('\n');
                        let _ = stream.write_all(encoded.as_bytes());
                        let _ = stream.flush();
                    }
                    continue;
                }
                let daemon_ref = Arc::clone(daemon);
                let stop_ref = Arc::clone(stop_flag);
                let reg_ref = Arc::clone(&stop_registry);
                let clients_ref = Arc::clone(&active_clients);
                let spawned = std::thread::Builder::new()
                    .name("fabsbp-ipc-client".to_owned())
                    .spawn(move || {
                        struct ClientSlotGuard(Arc<AtomicUsize>);
                        impl Drop for ClientSlotGuard {
                            fn drop(&mut self) {
                                self.0.fetch_sub(1, Ordering::AcqRel);
                            }
                        }
                        let _slot = ClientSlotGuard(clients_ref);
                        handle_client_stream(stream, &daemon_ref, &stop_ref, &reg_ref);
                    });
                if spawned.is_err() {
                    active_clients.fetch_sub(1, Ordering::AcqRel);
                }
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
    stop_registry: &Arc<Mutex<Option<fabsbp_protocol::live_manual::LiveStopHandle>>>,
) {
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));

    let Ok(mut writer) = stream.try_clone() else {
        return;
    };
    let mut reader = BufReader::new(stream);

    loop {
        let line = match read_bounded_line(&mut reader, MAX_IPC_REQUEST_BYTES) {
            Ok(Some(l)) => l,
            Ok(None) | Err(BoundedReadError::Io(_)) => break,
            Err(BoundedReadError::TooLarge { max_bytes }) => {
                let err_resp = DaemonResponse::Error {
                    code: "PAYLOAD_TOO_LARGE".to_owned(),
                    message: format!("requête IPC trop volumineuse (> {max_bytes} octets)"),
                };
                if let Ok(mut encoded) = serde_json::to_string(&err_resp) {
                    encoded.push('\n');
                    let _ = writer.write_all(encoded.as_bytes());
                    let _ = writer.flush();
                }
                break;
            }
        };
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }

        let response = match serde_json::from_str::<DaemonRequestEnvelope>(trimmed) {
            Ok(envelope) => {
                // Fast-path lock-free Stop BEFORE waiting for the daemon mutex (`AUD-101` + `AUD-102`):
                // triggers ONCE here and passes `fast_stop_triggered` so `handle_request_with_stop_state`
                // NEVER fires a duplicate stop signal (which would arm the 2nd-Stop retract halt!).
                let mut fast_stop_triggered = false;
                if envelope.protocol_version == IPC_PROTOCOL_VERSION
                    && matches!(
                        envelope.payload,
                        DaemonRequest::LiveStopMotion | DaemonRequest::SimAbortJob
                    )
                {
                    if let Ok(reg) = stop_registry.lock() {
                        if let Some(ref handle) = *reg {
                            handle.trigger_stop();
                            fast_stop_triggered = true;
                        }
                    }
                }
                let mut guard = daemon
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                let should_stop = matches!(envelope.payload, DaemonRequest::ShutdownIfIdle)
                    && guard.is_idle_for_shutdown();
                let resp =
                    match guard.handle_request_with_stop_state(&envelope, fast_stop_triggered) {
                        Ok(ok) => ok,
                        Err(err @ DaemonError::UnsupportedProtocolVersion { .. }) => {
                            DaemonResponse::Error {
                                code: "UNSUPPORTED_PROTOCOL_VERSION".to_owned(),
                                message: err.to_string(),
                            }
                        }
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
