//! Encrypted local `Wi-Fi` mobile remote-control session (`R-031`).
//!
//! Boundary & safety contract (`ADR-0001`):
//! - Closed by default: ZERO listening TCP port until explicitly started from the desktop (`RemoteStartSession`).
//! - Uses TLS (`rustls` + `rcgen` Workshop Root CA & dynamic SAN server certificate) and a one-time
//!   session password that NEVER enters URLs, `DaemonSnapshot`, journals, or diagnostic exports.
//! - Permits at most ONE authenticated mobile controller at a time, immediately revocable from desktop.
//! - Exposes strictly the narrow mobile allowlist (`RemoteDaemonTarget`) — local Unix IPC stays private.

#[path = "remote_mobile_html.rs"]
mod remote_mobile_html;

use crate::DaemonError;
use fabsbp_core::{Axis, ExecutionLifecycle, Point3Mm, ZReferenceSurface};
use rcgen::{
    date_time_ymd, BasicConstraints, Certificate, CertificateParams, DistinguishedName, DnType,
    ExtendedKeyUsagePurpose, IsCa, KeyPair, KeyUsagePurpose, SanType, SerialNumber,
};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{HashSet, VecDeque};
use std::fs;
use std::io::{Read, Write};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

type StopRegistry = Arc<Mutex<Option<fabsbp_protocol::live_manual::LiveStopHandle>>>;

const CA_CERT_FILENAME: &str = "workshop-root-ca.crt.pem";
const CA_KEY_FILENAME: &str = "workshop-root-ca.key.pem";
const SESSION_COOKIE_NAME: &str = "fabsbp_remote_sid";
const CSRF_HEADER_NAME: &str = "X-FabSBP-CSRF";
const HOLD_LEASE_TTL: Duration = Duration::from_millis(450);
const WATCHDOG_TICK: Duration = Duration::from_millis(50);
pub(crate) const MAX_TELEMETRY_AGE_MS: u64 = 1500;
const MAX_FAILED_LOGINS: u32 = 5;
const MAX_NONCE_HISTORY: usize = 512;
const MAX_HTTP_HEADER_BYTES: usize = 16 * 1024;
const MAX_HTTP_BODY_BYTES: usize = 32 * 1024;
const PASSWORD_ALPHABET: &[u8; 32] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

/// Who currently holds active jog/probe control (`R-031`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RemoteActiveController {
    #[default]
    Desktop,
    Mobile,
}

/// Public metadata of the single paired mobile device (contains ZERO secrets).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemoteConnectedClientDto {
    pub client_id: String,
    pub device_label: String,
    pub connected_at_epoch_ms: u64,
    pub last_seen_epoch_ms: u64,
}

/// Public remote-session status embedded in `DaemonSnapshot` (contains ZERO secrets, `R-028` / `R-031`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemoteSessionStatusDto {
    pub active: bool,
    pub listen_port: Option<u16>,
    pub listen_urls: Vec<String>,
    pub started_at_epoch_ms: Option<u64>,
    pub expires_at_epoch_ms: Option<u64>,
    pub remaining_secs: u64,
    pub locale: String,
    pub display_units: String,
    pub tls_ca_fingerprint_sha256: Option<String>,
    pub tls_leaf_fingerprint_sha256: Option<String>,
    pub connected_client: Option<RemoteConnectedClientDto>,
    pub active_controller: RemoteActiveController,
}

impl Default for RemoteSessionStatusDto {
    fn default() -> Self {
        Self {
            active: false,
            listen_port: None,
            listen_urls: Vec::new(),
            started_at_epoch_ms: None,
            expires_at_epoch_ms: None,
            remaining_secs: 0,
            locale: "fr".to_owned(),
            display_units: "mm".to_owned(),
            tls_ca_fingerprint_sha256: None,
            tls_leaf_fingerprint_sha256: None,
            connected_client: None,
            active_controller: RemoteActiveController::Desktop,
        }
    }
}

/// Sanitized mobile telemetry view (contains ZERO secrets and ZERO personal host paths).
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RemoteMobileStateDto {
    pub server_epoch_ms: u64,
    pub telemetry_age_ms: Option<u64>,
    pub control_epoch: u64,
    pub active_probe_id: Option<u64>,
    pub live_mode: bool,
    pub connected: bool,
    pub authority_level: u8,
    pub locale: String,
    pub display_units: String,
    pub machine_pos_mm: Point3Mm,
    pub work_pos_mm: Point3Mm,
    pub position_provenance: String,
    pub xy_homed: bool,
    pub xy_origin_trusted: bool,
    pub z_reference_trusted: bool,
    pub z_reference_surface: Option<ZReferenceSurface>,
    pub target_z_surface: ZReferenceSurface,
    pub expected_job_z_surface: ZReferenceSurface,
    pub z_plate_enabled: bool,
    pub z_plate_thickness_mm: Option<f64>,
    pub lifecycle: ExecutionLifecycle,
    pub moving: bool,
    pub pause_requested: bool,
    pub has_alarm: bool,
    pub alarm_message: Option<String>,
    pub loaded_job_name: Option<String>,
    pub probe_context_hash: String,
    pub active_controller: RemoteActiveController,
}

/// Narrow mobile action interface implemented by `MachineDaemon<T>` (`ADR-0001`, `R-031`).
pub trait RemoteDaemonTarget: Send {
    fn remote_mobile_state(
        &mut self,
        locale: &str,
        display_units: &str,
        active_controller: RemoteActiveController,
    ) -> RemoteMobileStateDto;
    /// Execute a bounded single-increment jog.
    ///
    /// # Errors
    /// Returns a human-readable refusal message if motion is unsafe or out of bounds.
    fn remote_step_jog(&mut self, axis: Axis, step_mm: f64) -> Result<(), String>;
    /// Start a lease-bounded continuous hold jog.
    ///
    /// # Errors
    /// Returns a human-readable refusal message if hold jog cannot start.
    fn remote_start_hold_jog(&mut self, axis: Axis, dir: i8) -> Result<u64, String>;
    /// Renew an active hold-jog lease.
    ///
    /// # Errors
    /// Returns an error string if the underlying transport fails.
    fn remote_renew_hold_jog(&mut self, lease_id: u64) -> Result<bool, String>;
    fn remote_stop_motion(&mut self, already_signaled: bool);
    /// Age of the last actual controller observation, or zero in simulation.
    fn remote_observation_age_ms(&self) -> Option<u64>;
    fn remote_operation_id(&mut self) -> Option<u64>;
    /// Start an interruptible `R-041` Z-probe cycle.
    ///
    /// # Errors
    /// Returns a human-readable refusal message if `R-041` preconditions fail.
    fn remote_start_z_probe(
        &mut self,
        target_surface: ZReferenceSurface,
        observed_surface: ZReferenceSurface,
        plate_confirmed: bool,
        clip_confirmed: bool,
        expected_context_hash: &str,
    ) -> Result<u64, String>;
    /// Request program pause.
    ///
    /// # Errors
    /// Returns a human-readable refusal message if no active job can be paused.
    fn remote_request_pause(&mut self) -> Result<(), String>;
    fn remote_request_stop(&mut self, already_signaled: bool);
}

/// Structured HTTP response returned by [`RemoteWebController::handle_http_request_for_test`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteHttpTestResponse {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl RemoteHttpTestResponse {
    /// Case-insensitive header lookup.
    #[must_use]
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }

    /// Decode response body as UTF-8 (lossy).
    #[must_use]
    pub fn body_text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }

    /// Deserialize JSON response body.
    ///
    /// # Errors
    /// Returns `serde_json::Error` if the body is not valid JSON for `T`.
    pub fn json<T: serde::de::DeserializeOwned>(&self) -> Result<T, serde_json::Error> {
        serde_json::from_slice(&self.body)
    }
}

/// Default directory storing the persistent Workshop Root CA (`~/.fabsbp/remote-tls`).
#[must_use]
pub fn default_remote_tls_dir() -> PathBuf {
    std::env::var_os("HOME")
        .map_or_else(std::env::temp_dir, PathBuf::from)
        .join(".fabsbp")
        .join("remote-tls")
}

struct AuthenticatedMobileClient {
    dto: RemoteConnectedClientDto,
    session_cookie: String,
    csrf_token: String,
    last_activity_instant: Instant,
}

struct ActiveHoldLease {
    gesture_id: String,
    public_lease_id: u64,
    daemon_lease_id: u64,
    expires_at: Instant,
}

struct SessionState {
    active: bool,
    listen_port: u16,
    listen_urls: Vec<String>,
    allowed_hosts: Vec<String>,
    started_at_epoch_ms: u64,
    expires_at_epoch_ms: u64,
    expires_at_instant: Instant,
    locale: String,
    display_units: String,
    ca_fingerprint_sha256: String,
    leaf_fingerprint_sha256: String,
    password: String,
    failed_login_attempts: u32,
    client: Option<AuthenticatedMobileClient>,
    active_controller: RemoteActiveController,
    control_epoch: u64,
    next_public_lease_id: u64,
    active_hold_lease: Option<ActiveHoldLease>,
    active_probe: Option<u64>,
    active_step: Option<u64>,
    pending_stop: Option<bool>,
    probe_heartbeat_ttl: Duration,
    used_gesture_ids: VecDeque<String>,
    used_gesture_set: HashSet<String>,
    step_nonces: VecDeque<(String, Result<(), String>)>,
    probe_nonces: VecDeque<(String, Result<u64, String>)>,
}

impl SessionState {
    fn take_owned_motion(&mut self) -> bool {
        let hold = self.active_hold_lease.take();
        let probe = self.active_probe.take();
        let step = self.active_step.take();
        hold.is_some() || probe.is_some() || step.is_some()
    }

    fn reconcile_operation(&mut self, daemon: &mut dyn RemoteDaemonTarget) {
        if self.active_probe.is_some() || self.active_step.is_some() {
            let current = daemon.remote_operation_id();
            self.active_probe = self.active_probe.filter(|id| Some(*id) == current);
            self.active_step = self.active_step.filter(|id| Some(*id) == current);
        }
    }

    fn take_control(&mut self) -> Option<bool> {
        self.active_controller = RemoteActiveController::Desktop;
        self.control_epoch = self.control_epoch.saturating_add(1);
        let owned = self.take_owned_motion();
        self.pending_stop.take().or(owned.then_some(false))
    }

    fn clear_secrets_and_deactivate(&mut self) -> Option<bool> {
        self.active = false;
        self.password.clear();
        self.client = None;
        self.used_gesture_ids.clear();
        self.used_gesture_set.clear();
        self.step_nonces.clear();
        self.probe_nonces.clear();
        self.take_control()
    }

    fn expire_if_due(&mut self, shared: &SessionShared) {
        let now = Instant::now();
        if self.active {
            let session_expired = now >= self.expires_at_instant;
            let lost_hold = self
                .active_hold_lease
                .as_ref()
                .is_some_and(|l| now >= l.expires_at);
            let lost_probe = self.active_probe.is_some()
                && self.client.as_ref().is_none_or(|c| {
                    now.saturating_duration_since(c.last_activity_instant)
                        >= self.probe_heartbeat_ttl
                });
            let pending = if session_expired {
                shared.shutdown.store(true, Ordering::Release);
                self.clear_secrets_and_deactivate()
            } else if lost_hold || lost_probe {
                self.take_control()
            } else {
                None
            };
            if let Some(signaled) = pending {
                self.pending_stop = Some(signaled || trigger_fast_live_stop(shared));
            }
        }
    }

    fn record_gesture_id(&mut self, gesture_id: &str) -> bool {
        if self.used_gesture_set.contains(gesture_id) {
            return false;
        }
        if self.used_gesture_ids.len() >= MAX_NONCE_HISTORY {
            if let Some(evicted) = self.used_gesture_ids.pop_front() {
                self.used_gesture_set.remove(&evicted);
            }
        }
        self.used_gesture_ids.push_back(gesture_id.to_owned());
        self.used_gesture_set.insert(gesture_id.to_owned());
        true
    }

    fn status_dto(&self) -> RemoteSessionStatusDto {
        if !self.active {
            return RemoteSessionStatusDto::default();
        }
        let now = Instant::now();
        if now >= self.expires_at_instant {
            return RemoteSessionStatusDto::default();
        }
        let remaining_dur = self.expires_at_instant.saturating_duration_since(now);
        let remaining_secs = remaining_dur
            .as_secs()
            .saturating_add(u64::from(remaining_dur.subsec_nanos() > 0));
        RemoteSessionStatusDto {
            active: true,
            listen_port: Some(self.listen_port),
            listen_urls: self.listen_urls.clone(),
            started_at_epoch_ms: Some(self.started_at_epoch_ms),
            expires_at_epoch_ms: Some(self.expires_at_epoch_ms),
            remaining_secs,
            locale: self.locale.clone(),
            display_units: self.display_units.clone(),
            tls_ca_fingerprint_sha256: Some(self.ca_fingerprint_sha256.clone()),
            tls_leaf_fingerprint_sha256: Some(self.leaf_fingerprint_sha256.clone()),
            connected_client: self.client.as_ref().map(|c| c.dto.clone()),
            active_controller: self.active_controller,
        }
    }
}

struct SessionShared {
    state: Mutex<SessionState>,
    daemon_weak: Option<Weak<Mutex<dyn RemoteDaemonTarget>>>,
    live_stop_registry: Option<StopRegistry>,
    pending_job_stops: Arc<AtomicUsize>,
    shutdown: AtomicBool,
}

struct RunningSessionHandle {
    shared: Arc<SessionShared>,
    accept_join: Option<JoinHandle<()>>,
    watchdog_join: Option<JoinHandle<()>>,
}

impl RunningSessionHandle {
    fn shutdown_and_join(&mut self) -> Option<bool> {
        let pending = self
            .shared
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clear_secrets_and_deactivate();
        let pending = pending.map(|already| already || trigger_fast_live_stop(&self.shared));
        self.shared.shutdown.store(true, Ordering::Release);
        if let Some(handle) = self.accept_join.take() {
            let _ = handle.join();
        }
        // The watchdog only ever tries the daemon mutex. Closing under IPC cannot deadlock.
        if let Some(handle) = self.watchdog_join.take() {
            if handle.thread().id() != thread::current().id() {
                let _ = handle.join();
            }
        }
        pending
    }
}

/// Controller owned by `MachineDaemon` managing the optional on-demand HTTPS session.
pub struct RemoteWebController {
    tls_dir: PathBuf,
    daemon_weak: Option<Weak<Mutex<dyn RemoteDaemonTarget>>>,
    running: Option<RunningSessionHandle>,
    live_stop_registry: Option<StopRegistry>,
    pending_job_stops: Arc<AtomicUsize>,
}

impl Default for RemoteWebController {
    fn default() -> Self {
        Self::new(default_remote_tls_dir())
    }
}

impl Drop for RemoteWebController {
    fn drop(&mut self) {
        self.close_standalone();
    }
}

impl RemoteWebController {
    #[must_use]
    pub fn new(tls_dir: PathBuf) -> Self {
        Self {
            tls_dir,
            daemon_weak: None,
            running: None,
            live_stop_registry: None,
            pending_job_stops: Arc::new(AtomicUsize::new(0)),
        }
    }

    pub fn set_tls_dir(&mut self, dir: PathBuf) {
        self.tls_dir = dir;
    }

    pub fn bind_daemon(
        &mut self,
        weak: Weak<Mutex<dyn RemoteDaemonTarget>>,
        registry: StopRegistry,
    ) {
        self.live_stop_registry = Some(registry);
        self.daemon_weak = Some(weak);
    }

    #[must_use]
    pub fn status(&self) -> RemoteSessionStatusDto {
        let Some(ref run) = self.running else {
            return RemoteSessionStatusDto::default();
        };
        let guard = run
            .shared
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.status_dto()
    }

    /// Start an encrypted local HTTPS remote-control session with a fresh temporary password.
    ///
    /// # Errors
    /// Returns `DaemonError` if `ttl_secs == 0`, TLS CA/leaf generation fails, or TCP bind fails.
    #[allow(clippy::needless_pass_by_value)]
    pub fn start_session(
        &mut self,
        ttl_secs: u64,
        locale: String,
        display_units: String,
        address: Ipv4Addr,
    ) -> Result<(RemoteSessionStatusDto, String), DaemonError> {
        self.start_session_internal(ttl_secs, &locale, &display_units, address, true)
    }

    /// Start an in-memory session (with full CA/leaf generation and 50 ms watchdog, without TCP socket bind)
    /// for deterministic integration tests in environments restricting socket binds.
    ///
    /// # Errors
    /// Returns `DaemonError` if `ttl_secs == 0` or TLS certificate generation fails.
    pub fn start_session_in_memory_for_test(
        &mut self,
        ttl_secs: u64,
        locale: &str,
        display_units: &str,
    ) -> Result<(RemoteSessionStatusDto, String), DaemonError> {
        self.start_session_internal(ttl_secs, locale, display_units, Ipv4Addr::LOCALHOST, false)
    }

    /// Process a raw HTTP/1.1 request against the active session directly in memory.
    #[must_use]
    pub fn handle_http_request_for_test(&self, raw_http_request: &[u8]) -> RemoteHttpTestResponse {
        let Some(ref run) = self.running else {
            return parse_and_reject_inactive(raw_http_request);
        };
        handle_raw_http_bytes(&run.shared, raw_http_request)
    }

    fn start_session_internal(
        &mut self,
        ttl_secs: u64,
        locale: &str,
        display_units: &str,
        address: Ipv4Addr,
        bind_tcp: bool,
    ) -> Result<(RemoteSessionStatusDto, String), DaemonError> {
        if ttl_secs == 0 {
            return Err(DaemonError::Ipc(
                "durée de session télécommande invalide (ttl_secs > 0 requis)".to_owned(),
            ));
        }
        self.close_standalone();

        let ca = load_or_create_workshop_ca(&self.tls_dir)?;
        let lan_ipv4s = if address.is_loopback() {
            vec![]
        } else {
            vec![address]
        };
        let leaf = generate_leaf_server_cert(&ca, &lan_ipv4s)?;
        let tls_config = build_rustls_server_config(&leaf.cert_der, &ca.cert_der, leaf.key_der)?;
        let (listener_opt, port) = bind_optional_tcp_listener(address, bind_tcp)?;
        let (listen_urls, allowed_hosts) = build_listen_urls_and_hosts(&lan_ipv4s, port);

        let norm_locale = normalize_locale(locale);
        let norm_units = normalize_units(display_units);
        let password = generate_session_password()?;
        let now_ms = current_epoch_ms();
        let ttl_clamped = ttl_secs.min(86_400);
        let expires_at_epoch_ms = now_ms.saturating_add(ttl_clamped.saturating_mul(1000));
        let expires_at_instant = Instant::now() + Duration::from_secs(ttl_clamped);

        let state = SessionState {
            active: true,
            listen_port: port,
            listen_urls,
            allowed_hosts,
            started_at_epoch_ms: now_ms,
            expires_at_epoch_ms,
            expires_at_instant,
            locale: norm_locale,
            display_units: norm_units,
            ca_fingerprint_sha256: ca.fingerprint_sha256,
            leaf_fingerprint_sha256: leaf.fingerprint_sha256,
            password: password.clone(),
            failed_login_attempts: 0,
            client: None,
            active_controller: RemoteActiveController::Desktop,
            control_epoch: 1,
            next_public_lease_id: 1,
            active_hold_lease: None,
            active_probe: None,
            active_step: None,
            pending_stop: None,
            probe_heartbeat_ttl: HOLD_LEASE_TTL,
            used_gesture_ids: VecDeque::new(),
            used_gesture_set: HashSet::new(),
            step_nonces: VecDeque::new(),
            probe_nonces: VecDeque::new(),
        };
        let dto = state.status_dto();

        let shared = Arc::new(SessionShared {
            state: Mutex::new(state),
            daemon_weak: self.daemon_weak.clone(),
            live_stop_registry: self.live_stop_registry.clone(),
            pending_job_stops: Arc::clone(&self.pending_job_stops),
            shutdown: AtomicBool::new(false),
        });

        let accept_join = listener_opt.map(|listener| {
            let shared_accept = Arc::clone(&shared);
            let tls_cfg = Arc::new(tls_config);
            thread::spawn(move || run_tls_accept_loop(&listener, &tls_cfg, &shared_accept))
        });

        let shared_watchdog = Arc::clone(&shared);
        let watchdog_join = Some(thread::spawn(move || {
            run_watchdog_loop(&shared_watchdog);
        }));

        self.running = Some(RunningSessionHandle {
            shared,
            accept_join,
            watchdog_join,
        });

        Ok((dto, password))
    }

    /// Under desktop IPC the caller already owns the daemon and applies the returned stop.
    /// Standalone controllers (including Drop) deliver it directly when possible.
    pub fn stop_session(&mut self) -> Option<bool> {
        let mut handle = self.running.take()?;
        handle.shutdown_and_join()
    }

    fn close_standalone(&mut self) {
        if let Some(signaled) = self.stop_session() {
            if let Some(daemon) = self.daemon_weak.as_ref().and_then(Weak::upgrade) {
                daemon
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .remote_stop_motion(signaled);
            }
        }
    }

    pub(crate) fn job_stop_pending(&self) -> bool {
        self.pending_job_stops.load(Ordering::Acquire) != 0
    }

    pub fn on_desktop_takeover(&self) -> Option<bool> {
        let run = self.running.as_ref()?;
        run.shared
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take_control()
    }

    /// Export the durable local Workshop Root CA PEM certificate and its SHA-256 DER fingerprint.
    ///
    /// # Errors
    /// Returns `DaemonError` if reading or initializing the CA directory fails.
    pub fn export_ca_certificate(&self) -> Result<(String, String), DaemonError> {
        let ca = load_or_create_workshop_ca(&self.tls_dir)?;
        Ok((ca.cert_pem, ca.fingerprint_sha256))
    }

    /// Updates active locale and display units on a running mobile session (`R-031`).
    pub fn update_preferences(&self, locale: &str, display_units: &str) {
        let Some(ref run) = self.running else {
            return;
        };
        let mut guard = run
            .shared
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if guard.active {
            guard.locale = normalize_locale(locale);
            guard.display_units = normalize_units(display_units);
        }
    }

    /// Overrides the mobile Z-probe heartbeat timeout for deterministic Wi-Fi-loss integration tests.
    pub fn set_probe_heartbeat_ttl_for_test(&self, ttl: Duration) {
        if let Some(ref run) = self.running {
            let mut guard = run
                .shared
                .state
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            guard.probe_heartbeat_ttl = ttl;
        }
    }
}

fn bind_optional_tcp_listener(
    address: Ipv4Addr,
    bind_tcp: bool,
) -> Result<(Option<TcpListener>, u16), DaemonError> {
    if !bind_tcp {
        return Ok((None, 8443));
    }
    if address.is_unspecified() || address.is_multicast() || address.is_broadcast() {
        return Err(DaemonError::Ipc(
            "choisissez une adresse locale de l’atelier".into(),
        ));
    }
    let listener = TcpListener::bind(SocketAddr::new(address.into(), 0))
        .map_err(|e| DaemonError::Ipc(format!("échec ouverture port HTTPS télécommande: {e}")))?;
    listener.set_nonblocking(true).map_err(|e| {
        DaemonError::Ipc(format!(
            "échec configuration socket HTTPS non-bloquant: {e}"
        ))
    })?;
    let local_port = listener
        .local_addr()
        .map_err(|e| DaemonError::Ipc(format!("adresse locale HTTPS illisible: {e}")))?
        .port();
    Ok((Some(listener), local_port))
}

fn build_listen_urls_and_hosts(lan_ipv4s: &[Ipv4Addr], port: u16) -> (Vec<String>, Vec<String>) {
    let mut listen_urls = Vec::new();
    let mut allowed_hosts = Vec::new();
    for &ip in lan_ipv4s {
        let url = format!("https://{ip}:{port}");
        if !listen_urls.contains(&url) {
            listen_urls.push(url);
        }
        let host = ip.to_string();
        if !allowed_hosts.contains(&host) {
            allowed_hosts.push(host);
        }
    }
    if lan_ipv4s.is_empty() {
        allowed_hosts.extend(["127.0.0.1".to_owned(), "localhost".to_owned()]);
        listen_urls.push(format!("https://127.0.0.1:{port}"));
        listen_urls.push(format!("https://localhost:{port}"));
    }
    (listen_urls, allowed_hosts)
}

fn trigger_fast_live_stop(shared: &SessionShared) -> bool {
    if let Some(reg) = &shared.live_stop_registry {
        if let Ok(guard) = reg.lock() {
            if let Some(ref handle) = *guard {
                handle.trigger_stop();
                return true;
            }
        }
    }
    false
}

fn run_watchdog_loop(shared: &SessionShared) {
    loop {
        thread::sleep(WATCHDOG_TICK);
        let arc = shared.daemon_weak.as_ref().and_then(Weak::upgrade);
        // Same order as desktop and HTTP admission. Never wait for the daemon here.
        let mut daemon = arc.as_ref().and_then(|d| d.try_lock().ok());
        let mut state = shared
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(ref mut d) = daemon {
            state.reconcile_operation(&mut **d);
        }
        state.expire_if_due(shared);
        if let Some(ref mut d) = daemon {
            if let Some(signaled) = state.pending_stop.take() {
                d.remote_stop_motion(signaled);
            }
        }
        if shared.shutdown.load(Ordering::Acquire) && state.pending_stop.is_none() {
            break;
        }
    }
}

fn run_tls_accept_loop(
    listener: &TcpListener,
    tls_config: &Arc<rustls::ServerConfig>,
    shared: &Arc<SessionShared>,
) {
    let workers = Arc::new(AtomicUsize::new(0));
    while !shared.shutdown.load(Ordering::Acquire) {
        match listener.accept() {
            Ok((stream, _peer)) => {
                if shared.shutdown.load(Ordering::Acquire) {
                    drop(stream);
                    break;
                }
                let cfg = Arc::clone(tls_config);
                let sh = Arc::clone(shared);
                if workers.load(Ordering::Acquire) >= 16 {
                    continue;
                }
                workers.fetch_add(1, Ordering::AcqRel);
                let slots = Arc::clone(&workers);
                if thread::Builder::new()
                    .spawn(move || {
                        serve_single_tls_connection(stream, cfg, &sh);
                        slots.fetch_sub(1, Ordering::AcqRel);
                    })
                    .is_err()
                {
                    workers.fetch_sub(1, Ordering::AcqRel);
                }
            }
            Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(12));
            }
            Err(_) => {
                if shared.shutdown.load(Ordering::Acquire) {
                    break;
                }
                thread::sleep(Duration::from_millis(20));
            }
        }
    }
}

fn serve_single_tls_connection(
    stream: TcpStream,
    tls_config: Arc<rustls::ServerConfig>,
    shared: &SessionShared,
) {
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_nodelay(true);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));

    let Ok(conn) = rustls::ServerConnection::new(tls_config) else {
        return;
    };
    let mut tls_stream = rustls::StreamOwned::new(conn, stream);

    let Some(raw_req) = read_bounded_http_request(&mut tls_stream) else {
        return;
    };
    let resp = handle_raw_http_bytes(shared, &raw_req);
    let wire = encode_http_response(&resp);
    let _ = tls_stream.write_all(&wire);
    tls_stream.conn.send_close_notify();
    let _ = tls_stream.flush();
}

fn read_bounded_http_request(stream: &mut impl Read) -> Option<Vec<u8>> {
    let mut buf = Vec::with_capacity(2048);
    let mut chunk = [0_u8; 1024];
    let header_end = loop {
        let n = stream.read(&mut chunk).ok()?;
        if n == 0 {
            return if buf.is_empty() { None } else { Some(buf) };
        }
        buf.extend_from_slice(&chunk[..n]);
        if let Some(idx) = find_double_crlf(&buf) {
            break idx;
        }
        if buf.len() > MAX_HTTP_HEADER_BYTES {
            return Some(buf);
        }
    };

    let header_bytes = &buf[..header_end];
    let content_len = parse_content_length(header_bytes).unwrap_or(0);
    if content_len > MAX_HTTP_BODY_BYTES {
        return Some(buf);
    }
    let total_needed = header_end + 4 + content_len;
    while buf.len() < total_needed {
        let remaining = total_needed - buf.len();
        let to_read = remaining.min(chunk.len());
        let n = stream.read(&mut chunk[..to_read]).ok()?;
        if n == 0 {
            break;
        }
        buf.extend_from_slice(&chunk[..n]);
    }
    Some(buf)
}

fn find_double_crlf(buf: &[u8]) -> Option<usize> {
    buf.windows(4).position(|w| w == b"\r\n\r\n")
}

fn parse_content_length(header_bytes: &[u8]) -> Option<usize> {
    let text = std::str::from_utf8(header_bytes).ok()?;
    for line in text.lines().skip(1) {
        if let Some((name, val)) = line.split_once(':') {
            if name.trim().eq_ignore_ascii_case("content-length") {
                return val.trim().parse::<usize>().ok();
            }
        }
    }
    None
}

struct ParsedHttpRequest {
    method: String,
    path: String,
    has_secret_query: bool,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

impl ParsedHttpRequest {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }
}

enum HttpParseError {
    BadRequest,
    HeadersTooLarge,
    PayloadTooLarge,
}

fn parse_http_request(raw: &[u8]) -> Result<ParsedHttpRequest, HttpParseError> {
    let Some(header_end) = find_double_crlf(raw) else {
        if raw.len() > MAX_HTTP_HEADER_BYTES {
            return Err(HttpParseError::HeadersTooLarge);
        }
        return Err(HttpParseError::BadRequest);
    };
    if header_end > MAX_HTTP_HEADER_BYTES {
        return Err(HttpParseError::HeadersTooLarge);
    }
    let header_str =
        std::str::from_utf8(&raw[..header_end]).map_err(|_| HttpParseError::BadRequest)?;
    let mut lines = header_str.split("\r\n");
    let req_line = lines.next().ok_or(HttpParseError::BadRequest)?;
    let mut parts = req_line.split_whitespace();
    let method = parts
        .next()
        .ok_or(HttpParseError::BadRequest)?
        .to_ascii_uppercase();
    let raw_target = parts.next().ok_or(HttpParseError::BadRequest)?;
    let _version = parts.next().ok_or(HttpParseError::BadRequest)?;

    let (path_only, has_secret_query) = if let Some((p, q)) = raw_target.split_once('?') {
        let lower_q = q.to_ascii_lowercase();
        let secret_in_url = lower_q.contains("password")
            || lower_q.contains("pwd")
            || lower_q.contains("token")
            || lower_q.contains("sid");
        (p, secret_in_url)
    } else {
        (raw_target, false)
    };

    let mut headers = Vec::new();
    let mut content_len: Option<usize> = None;
    for line in lines {
        if line.is_empty() {
            continue;
        }
        let (k, v) = line.split_once(':').ok_or(HttpParseError::BadRequest)?;
        let key = k.trim().to_owned();
        let val = v.trim().to_owned();
        if key.eq_ignore_ascii_case("content-length") {
            let parsed = val
                .parse::<usize>()
                .map_err(|_| HttpParseError::BadRequest)?;
            if parsed > MAX_HTTP_BODY_BYTES {
                return Err(HttpParseError::PayloadTooLarge);
            }
            content_len = Some(parsed);
        }
        headers.push((key, val));
    }

    let body_slice = &raw[header_end + 4..];
    if body_slice.len() > MAX_HTTP_BODY_BYTES {
        return Err(HttpParseError::PayloadTooLarge);
    }
    let body = if let Some(expected) = content_len {
        if body_slice.len() < expected {
            return Err(HttpParseError::BadRequest);
        }
        body_slice[..expected].to_vec()
    } else {
        body_slice.to_vec()
    };

    Ok(ParsedHttpRequest {
        method,
        path: path_only.to_owned(),
        has_secret_query,
        headers,
        body,
    })
}

fn parse_and_reject_inactive(raw: &[u8]) -> RemoteHttpTestResponse {
    match parse_http_request(raw) {
        Ok(req) if req.path.starts_with("/api/") => {
            json_error_response(401, "session télécommande fermée ou expirée")
        }
        Ok(_) => json_error_response(503, "service télécommande inactif"),
        Err(HttpParseError::HeadersTooLarge) => {
            json_error_response(431, "en-têtes HTTP trop volumineux")
        }
        Err(HttpParseError::PayloadTooLarge) => {
            json_error_response(413, "corps HTTP trop volumineux")
        }
        Err(HttpParseError::BadRequest) => json_error_response(400, "requête HTTP malformée"),
    }
}

fn handle_raw_http_bytes(shared: &SessionShared, raw: &[u8]) -> RemoteHttpTestResponse {
    if shared.shutdown.load(Ordering::Acquire) {
        return parse_and_reject_inactive(raw);
    }
    let req = match parse_http_request(raw) {
        Ok(r) => r,
        Err(HttpParseError::HeadersTooLarge) => {
            return json_error_response(431, "en-têtes HTTP trop volumineux");
        }
        Err(HttpParseError::PayloadTooLarge) => {
            return json_error_response(413, "corps HTTP trop volumineux");
        }
        Err(HttpParseError::BadRequest) => {
            return json_error_response(400, "requête HTTP malformée");
        }
    };

    if req.has_secret_query {
        return json_error_response(400, "aucun secret ou jeton n'est accepté dans l'URL");
    }

    // Check active & non-expired session before serving anything.
    {
        let guard = shared
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if !guard.active {
            return if req.path.starts_with("/api/") {
                json_error_response(401, "session télécommande inactive")
            } else {
                json_error_response(503, "service télécommande inactif")
            };
        }
        if Instant::now() >= guard.expires_at_instant {
            return json_error_response(401, "session télécommande expirée");
        }
    }

    // Strict Origin verification on EVERY POST request (including login).
    if req.method == "POST" && !verify_post_origin(shared, &req) {
        return json_error_response(403, "origine HTTP non autorisée pour cette session locale");
    }

    match (req.method.as_str(), req.path.as_str()) {
        ("GET", "/" | "/index.html") => html_shell_response(),
        ("POST", "/api/auth/login") => handle_login(shared, &req),
        (_, path) if path.starts_with("/api/") => handle_authenticated_api(shared, &req),
        _ => json_error_response(404, "ressource introuvable"),
    }
}

fn verify_post_origin(shared: &SessionShared, req: &ParsedHttpRequest) -> bool {
    let Some(host_raw) = req.header("Host").map(str::trim) else {
        return false;
    };
    let Some(origin_raw) = req.header("Origin").map(str::trim) else {
        return false;
    };
    if host_raw.is_empty()
        || host_raw.contains('/')
        || host_raw.contains('@')
        || host_raw.chars().any(char::is_whitespace)
    {
        return false;
    }
    let expected_origin = format!("https://{host_raw}");
    if !origin_raw.eq_ignore_ascii_case(&expected_origin) {
        return false;
    }

    let (host_only, port_opt) = split_host_and_port(host_raw);
    let guard = shared
        .state
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if port_opt.is_some_and(|p| p != guard.listen_port) {
        return false;
    }
    guard
        .allowed_hosts
        .iter()
        .any(|allowed| allowed.eq_ignore_ascii_case(host_only))
}

fn split_host_and_port(host: &str) -> (&str, Option<u16>) {
    if let Some(rest) = host.strip_prefix('[') {
        if let Some((ipv6_inner, after)) = rest.split_once(']') {
            let bracketed_len = ipv6_inner.len() + 2;
            let host_part = &host[..bracketed_len];
            let port = after.strip_prefix(':').and_then(|p| p.parse::<u16>().ok());
            return (host_part, port);
        }
        return (host, None);
    }
    if let Some((h, p_str)) = host.rsplit_once(':') {
        if let Ok(p) = p_str.parse::<u16>() {
            return (h, Some(p));
        }
    }
    (host, None)
}

#[derive(Deserialize)]
struct LoginRequest {
    password: String,
    #[serde(default)]
    device_label: Option<String>,
}

fn handle_login(shared: &SessionShared, req: &ParsedHttpRequest) -> RemoteHttpTestResponse {
    let Ok(payload) = serde_json::from_slice::<LoginRequest>(&req.body) else {
        return json_error_response(400, "charge JSON de connexion invalide");
    };
    let presented_cookie = extract_session_cookie(req);

    let mut guard = shared
        .state
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if !guard.active || Instant::now() >= guard.expires_at_instant {
        return json_error_response(401, "session télécommande expirée");
    }
    if guard.failed_login_attempts >= MAX_FAILED_LOGINS {
        return json_error_response(
            429,
            "trop de tentatives erronées — relancez une nouvelle session depuis le poste",
        );
    }

    if !constant_time_eq_password(&guard.password, payload.password.trim()) {
        guard.failed_login_attempts = guard.failed_login_attempts.saturating_add(1);
        return json_error_response(401, "mot de passe de session invalide");
    }

    if let Some(ref existing) = guard.client {
        let same_client = presented_cookie.as_deref().is_some_and(|c| {
            constant_time_eq_bytes(c.as_bytes(), existing.session_cookie.as_bytes())
        });
        if !same_client {
            return json_error_response(
                409,
                "un appareil mobile commande déjà cette session — révoquez-le au poste ou déconnectez-le",
            );
        }
    }

    guard.failed_login_attempts = 0;
    let Ok(session_cookie) = random_hex_token(32) else {
        return json_error_response(500, "échec génération jeton de session");
    };
    let Ok(csrf_token) = random_hex_token(32) else {
        return json_error_response(500, "échec génération jeton CSRF");
    };
    let Ok(client_suffix) = random_hex_token(6) else {
        return json_error_response(500, "échec génération identifiant mobile");
    };

    let now_ms = current_epoch_ms();
    let label = sanitize_device_label(payload.device_label.as_deref(), req.header("User-Agent"));
    let client_id = format!("mob-{client_suffix}");
    let dto = RemoteConnectedClientDto {
        client_id: client_id.clone(),
        device_label: label,
        connected_at_epoch_ms: now_ms,
        last_seen_epoch_ms: now_ms,
    };
    guard.client = Some(AuthenticatedMobileClient {
        dto,
        session_cookie: session_cookie.clone(),
        csrf_token: csrf_token.clone(),
        last_activity_instant: Instant::now(),
    });

    let body = serde_json::json!({
        "ok": true,
        "client_id": client_id,
        "csrf_token": csrf_token,
        "locale": guard.locale,
        "display_units": guard.display_units,
        "expires_at_epoch_ms": guard.expires_at_epoch_ms,
    });
    drop(guard);

    let set_cookie = format!(
        "{SESSION_COOKIE_NAME}={session_cookie}; HttpOnly; Secure; SameSite=Strict; Path=/"
    );
    json_response_with_headers(200, &body, vec![("Set-Cookie".to_owned(), set_cookie)])
}

#[derive(Deserialize)]
struct StepJogRequest {
    #[serde(deserialize_with = "deserialize_axis_flexible")]
    axis: Axis,
    step_mm: f64,
    request_nonce: String,
}
#[derive(Deserialize)]
struct HoldStartRequest {
    #[serde(deserialize_with = "deserialize_axis_flexible")]
    axis: Axis,
    dir: i8,
    gesture_id: String,
}
#[derive(Deserialize)]
struct HoldRenewRequest {
    lease_id: u64,
    gesture_id: String,
}
#[derive(Deserialize)]
struct HoldStopRequest {
    gesture_id: String,
}
#[derive(Deserialize)]
struct ProbeZRequest {
    #[serde(deserialize_with = "deserialize_z_surface_flexible")]
    target_surface: ZReferenceSurface,
    #[serde(deserialize_with = "deserialize_z_surface_flexible")]
    observed_surface: ZReferenceSurface,
    plate_confirmed: bool,
    clip_confirmed: bool,
    expected_context_hash: String,
    request_nonce: String,
}
/// Capture the authority generation when the request arrives. Stop can signal the worker
/// here even when a desktop IPC request currently owns the daemon.
fn authenticate_request(
    shared: &SessionShared,
    req: &ParsedHttpRequest,
    is_stop: bool,
) -> Result<(String, u64, bool), RemoteHttpTestResponse> {
    let Some(cookie) = extract_session_cookie(req) else {
        return Err(json_error_response(401, "authentification mobile requise"));
    };
    {
        let mut state = shared
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if !state.active || Instant::now() >= state.expires_at_instant {
            return Err(json_error_response(401, "session expirée"));
        }
        let Some(client) = state.client.as_ref() else {
            return Err(json_error_response(401, "appareil révoqué"));
        };
        if !constant_time_eq_bytes(cookie.as_bytes(), client.session_cookie.as_bytes()) {
            return Err(json_error_response(401, "session invalide"));
        }
        if req.method == "POST"
            && !req.header(CSRF_HEADER_NAME).is_some_and(|token| {
                constant_time_eq_bytes(token.as_bytes(), client.csrf_token.as_bytes())
            })
        {
            return Err(json_error_response(403, "jeton CSRF invalide"));
        }
        let client_id = client.dto.client_id.clone();
        let signaled = if is_stop {
            let signaled = state.take_control().unwrap_or(false);
            shared.pending_job_stops.fetch_add(1, Ordering::AcqRel);
            signaled || trigger_fast_live_stop(shared)
        } else {
            false
        };
        Ok((client_id, state.control_epoch, signaled))
    }
}

fn handle_authenticated_api(
    shared: &SessionShared,
    req: &ParsedHttpRequest,
) -> RemoteHttpTestResponse {
    let route = (req.method.as_str(), req.path.as_str());
    let is_stop = route == ("POST", "/api/job/stop");
    let Some(arc) = shared.daemon_weak.as_ref().and_then(Weak::upgrade) else {
        return json_error_response(503, "démon indisponible");
    };
    let (client_id, epoch, signaled) = match authenticate_request(shared, req, is_stop) {
        Ok(admission) => admission,
        Err(response) => return response,
    };
    let mut daemon = arc
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut state = shared
        .state
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if is_stop {
        daemon.remote_request_stop(signaled);
        shared.pending_job_stops.fetch_sub(1, Ordering::AcqRel);
        return ok_response();
    }
    state.expire_if_due(shared);
    if !state.active
        || Instant::now() >= state.expires_at_instant
        || state
            .client
            .as_ref()
            .is_none_or(|c| c.dto.client_id != client_id)
    {
        return json_error_response(401, "session mobile interrompue");
    }
    if let Some(already) = state.pending_stop.take() {
        daemon.remote_stop_motion(already);
    }
    state.reconcile_operation(&mut *daemon);
    if route == ("GET", "/api/state") {
        let client = state.client.as_mut().expect("authenticated client");
        let csrf = client.csrf_token.clone();
        client.last_activity_instant = Instant::now();
        client.dto.last_seen_epoch_ms = current_epoch_ms();
        let epoch = state.control_epoch;
        let probe_id = state.active_probe;
        let owner = state.active_controller;
        let locale = state.locale.clone();
        let units = state.display_units.clone();
        drop(state);
        let mut dto = daemon.remote_mobile_state(&locale, &units, owner);
        dto.control_epoch = epoch;
        dto.active_probe_id = probe_id;
        return json_response_with_headers(200, &dto, vec![(CSRF_HEADER_NAME.to_owned(), csrf)]);
    }
    if route == ("POST", "/api/auth/logout") {
        return logout(&mut state, &mut *daemon);
    }
    if matches!(
        route,
        (
            "POST",
            "/api/jog/step" | "/api/jog/hold/start" | "/api/probe-z"
        )
    ) {
        let observed_epoch = req
            .header("X-FabSBP-Control-Epoch")
            .and_then(|v| v.parse::<u64>().ok());
        if state.control_epoch != epoch
            || observed_epoch != Some(epoch)
            || shared.pending_job_stops.load(Ordering::Acquire) != 0
        {
            return json_error_response(
                409,
                "commande périmée — relisez l’état et recommencez le geste",
            );
        }
        if daemon
            .remote_observation_age_ms()
            .is_none_or(|age| age > MAX_TELEMETRY_AGE_MS)
        {
            return json_error_response(409, "télémétrie du contrôleur périmée ou inconnue");
        }
    }
    match route {
        ("POST", "/api/jog/step") => handle_step_jog(&mut state, &mut *daemon, req),
        ("POST", "/api/jog/hold/start") => handle_hold_start(&mut state, &mut *daemon, req),
        ("POST", "/api/jog/hold/renew") => handle_hold_renew(&mut state, &mut *daemon, req),
        ("POST", "/api/jog/hold/stop") => handle_hold_stop(&mut state, &mut *daemon, req),
        ("POST", "/api/probe-z/cancel") => cancel_probe(&mut state, &mut *daemon, req),
        ("POST", "/api/probe-z") => handle_probe_z(&mut state, &mut *daemon, req),
        ("POST", "/api/job/pause") => match daemon.remote_request_pause() {
            Ok(()) => ok_response(),
            Err(msg) => json_error_response(409, &msg),
        },
        _ => json_error_response(404, "route API mobile non exposée"),
    }
}

fn logout(state: &mut SessionState, daemon: &mut dyn RemoteDaemonTarget) -> RemoteHttpTestResponse {
    if let Some(already) = state.take_control() {
        daemon.remote_stop_motion(already);
    }
    state.client = None;
    let cookie =
        format!("{SESSION_COOKIE_NAME}=; Max-Age=0; HttpOnly; Secure; SameSite=Strict; Path=/");
    json_response_with_headers(
        200,
        &serde_json::json!({"ok":true}),
        vec![("Set-Cookie".into(), cookie)],
    )
}

fn ok_response() -> RemoteHttpTestResponse {
    json_response(200, &serde_json::json!({"ok":true}))
}

fn valid_nonce(value: &str) -> bool {
    !value.trim().is_empty() && value.len() <= 128
}

fn handle_step_jog(
    state: &mut SessionState,
    daemon: &mut dyn RemoteDaemonTarget,
    req: &ParsedHttpRequest,
) -> RemoteHttpTestResponse {
    let Ok(p) = serde_json::from_slice::<StepJogRequest>(&req.body) else {
        return json_error_response(400, "paramètres du pas invalides");
    };
    if !valid_nonce(&p.request_nonce) {
        return json_error_response(400, "request_nonce invalide");
    }
    let prior = state
        .step_nonces
        .iter()
        .find(|(n, _)| n == &p.request_nonce);
    let replay = prior.is_some();
    let result = if let Some((_, result)) = prior {
        result.clone()
    } else {
        if state.active_hold_lease.is_some()
            || state.active_probe.is_some()
            || state.active_step.is_some()
        {
            return json_error_response(409, "mouvement en cours");
        }
        let result = daemon.remote_step_jog(p.axis, p.step_mm);
        if result.is_ok() {
            state.active_step = daemon.remote_operation_id();
            state.active_controller = RemoteActiveController::Mobile;
        }
        if state.step_nonces.len() >= MAX_NONCE_HISTORY {
            state.step_nonces.pop_front();
        }
        state
            .step_nonces
            .push_back((p.request_nonce, result.clone()));
        result
    };
    match result {
        Ok(()) => json_response(200, &serde_json::json!({"ok":true,"deduplicated":replay})),
        Err(msg) => json_error_response(409, &msg),
    }
}

fn handle_hold_start(
    state: &mut SessionState,
    daemon: &mut dyn RemoteDaemonTarget,
    req: &ParsedHttpRequest,
) -> RemoteHttpTestResponse {
    let Ok(p) = serde_json::from_slice::<HoldStartRequest>(&req.body) else {
        return json_error_response(400, "paramètres de maintien invalides");
    };
    if !valid_nonce(&p.gesture_id) || !matches!(p.dir, -1 | 1) {
        return json_error_response(400, "geste ou direction invalide");
    }
    if !state.record_gesture_id(&p.gesture_id) {
        return json_error_response(409, "geste déjà consommé");
    }
    if state.active_hold_lease.is_some() {
        state.take_control();
        daemon.remote_stop_motion(false);
        return json_error_response(409, "second appui — maintien interrompu");
    }
    if state.active_probe.is_some() || state.active_step.is_some() {
        return json_error_response(409, "mouvement en cours");
    }
    let id = match daemon.remote_start_hold_jog(p.axis, p.dir) {
        Ok(id) => id,
        Err(msg) => return json_error_response(409, &msg),
    };
    let lease_id = state.next_public_lease_id;
    state.next_public_lease_id = lease_id.saturating_add(1);
    state.active_controller = RemoteActiveController::Mobile;
    state.active_hold_lease = Some(ActiveHoldLease {
        gesture_id: p.gesture_id.clone(),
        public_lease_id: lease_id,
        daemon_lease_id: id,
        expires_at: Instant::now() + HOLD_LEASE_TTL,
    });
    json_response(
        200,
        &serde_json::json!({"ok":true,"lease_id":lease_id,"gesture_id":p.gesture_id,"lease_ttl_ms":450}),
    )
}

fn handle_hold_renew(
    state: &mut SessionState,
    daemon: &mut dyn RemoteDaemonTarget,
    req: &ParsedHttpRequest,
) -> RemoteHttpTestResponse {
    let Ok(p) = serde_json::from_slice::<HoldRenewRequest>(&req.body) else {
        return json_error_response(400, "bail invalide");
    };
    let Some(lease) = state.active_hold_lease.as_mut() else {
        return json_error_response(409, "aucun maintien actif");
    };
    if lease.public_lease_id != p.lease_id || lease.gesture_id != p.gesture_id {
        return json_error_response(409, "bail ou geste différent");
    }
    if daemon
        .remote_observation_age_ms()
        .is_none_or(|age| age > MAX_TELEMETRY_AGE_MS)
        || Instant::now() >= lease.expires_at
        || !matches!(
            daemon.remote_renew_hold_jog(lease.daemon_lease_id),
            Ok(true)
        )
    {
        state.take_control();
        daemon.remote_stop_motion(false);
        return json_error_response(409, "bail expiré");
    }
    lease.expires_at = Instant::now() + HOLD_LEASE_TTL;
    ok_response()
}

fn handle_hold_stop(
    state: &mut SessionState,
    daemon: &mut dyn RemoteDaemonTarget,
    req: &ParsedHttpRequest,
) -> RemoteHttpTestResponse {
    let Ok(p) = serde_json::from_slice::<HoldStopRequest>(&req.body) else {
        return json_error_response(400, "geste invalide");
    };
    if !valid_nonce(&p.gesture_id) {
        return json_error_response(400, "geste invalide");
    }
    state.record_gesture_id(&p.gesture_id);
    if state
        .active_hold_lease
        .as_ref()
        .is_some_and(|l| p.gesture_id == l.gesture_id)
    {
        state.active_hold_lease = None;
        daemon.remote_stop_motion(false);
    }
    ok_response()
}

fn cancel_probe(
    state: &mut SessionState,
    daemon: &mut dyn RemoteDaemonTarget,
    req: &ParsedHttpRequest,
) -> RemoteHttpTestResponse {
    #[derive(Deserialize)]
    struct Cancel {
        request_nonce: String,
    }
    let Ok(cancel) = serde_json::from_slice::<Cancel>(&req.body) else {
        return json_error_response(400, "identifiant du palpage requis");
    };
    if !valid_nonce(&cancel.request_nonce) {
        return json_error_response(400, "identifiant invalide");
    }
    if let Some((_, result)) = state
        .probe_nonces
        .iter()
        .find(|(nonce, _)| nonce == &cancel.request_nonce)
    {
        if result
            .as_ref()
            .is_ok_and(|id| state.active_probe == Some(*id))
        {
            state.take_control();
            daemon.remote_stop_motion(false);
        }
    } else {
        if state.probe_nonces.len() >= MAX_NONCE_HISTORY {
            state.probe_nonces.pop_front();
        }
        state
            .probe_nonces
            .push_back((cancel.request_nonce, Err("palpage annulé".into())));
    }
    ok_response()
}

fn handle_probe_z(
    state: &mut SessionState,
    daemon: &mut dyn RemoteDaemonTarget,
    req: &ParsedHttpRequest,
) -> RemoteHttpTestResponse {
    let Ok(p) = serde_json::from_slice::<ProbeZRequest>(&req.body) else {
        return json_error_response(400, "paramètres palpage invalides");
    };
    if !valid_nonce(&p.request_nonce) {
        return json_error_response(400, "request_nonce invalide");
    }
    let prior = state
        .probe_nonces
        .iter()
        .find(|(n, _)| n == &p.request_nonce);
    let replay = prior.is_some();
    let result = if let Some((_, result)) = prior {
        result.clone()
    } else {
        if state.active_hold_lease.is_some()
            || state.active_probe.is_some()
            || state.active_step.is_some()
        {
            return json_error_response(409, "mouvement en cours");
        }
        let result = daemon.remote_start_z_probe(
            p.target_surface,
            p.observed_surface,
            p.plate_confirmed,
            p.clip_confirmed,
            &p.expected_context_hash,
        );
        if let Ok(id) = result {
            state.active_probe = Some(id);
            state.active_controller = RemoteActiveController::Mobile;
            if let Some(client) = state.client.as_mut() {
                client.last_activity_instant = Instant::now();
            }
        }
        if state.probe_nonces.len() >= MAX_NONCE_HISTORY {
            state.probe_nonces.pop_front();
        }
        state
            .probe_nonces
            .push_back((p.request_nonce, result.clone()));
        result
    };
    match result {
        Ok(id) => json_response(
            200,
            &serde_json::json!({"ok":true,"deduplicated":replay,"probe_id":id}),
        ),
        Err(msg) => json_error_response(409, &msg),
    }
}

fn extract_session_cookie(req: &ParsedHttpRequest) -> Option<String> {
    for (k, v) in &req.headers {
        if k.eq_ignore_ascii_case("Cookie") {
            for part in v.split(';') {
                if let Some((name, val)) = part.trim().split_once('=') {
                    if name.trim() == SESSION_COOKIE_NAME {
                        let trimmed = val.trim();
                        if !trimmed.is_empty() {
                            return Some(trimmed.to_owned());
                        }
                    }
                }
            }
        }
    }
    None
}

fn html_shell_response() -> RemoteHttpTestResponse {
    RemoteHttpTestResponse {
        status: 200,
        headers: vec![
            (
                "Content-Type".to_owned(),
                "text/html; charset=utf-8".to_owned(),
            ),
            ("Cache-Control".to_owned(), "no-store".to_owned()),
            (
                "Content-Security-Policy".to_owned(),
                "default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; connect-src 'self'; base-uri 'none'; frame-ancestors 'none'".to_owned(),
            ),
            ("X-Frame-Options".to_owned(), "DENY".to_owned()),
            ("X-Content-Type-Options".to_owned(), "nosniff".to_owned()),
        ],
        body: remote_mobile_html::MOBILE_SHELL_HTML.as_bytes().to_vec(),
    }
}

fn json_response<T: Serialize>(status: u16, payload: &T) -> RemoteHttpTestResponse {
    json_response_with_headers(status, payload, Vec::new())
}

fn json_response_with_headers<T: Serialize>(
    status: u16,
    payload: &T,
    extra_headers: Vec<(String, String)>,
) -> RemoteHttpTestResponse {
    let body = serde_json::to_vec(payload).unwrap_or_else(|_| b"{}".to_vec());
    let mut headers = vec![
        (
            "Content-Type".to_owned(),
            "application/json; charset=utf-8".to_owned(),
        ),
        ("Cache-Control".to_owned(), "no-store".to_owned()),
        ("X-Content-Type-Options".to_owned(), "nosniff".to_owned()),
    ];
    headers.extend(extra_headers);
    RemoteHttpTestResponse {
        status,
        headers,
        body,
    }
}

fn json_error_response(status: u16, message: &str) -> RemoteHttpTestResponse {
    json_response(
        status,
        &serde_json::json!({ "ok": false, "error": message }),
    )
}

fn encode_http_response(resp: &RemoteHttpTestResponse) -> Vec<u8> {
    let reason = match resp.status {
        200 => "OK",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        409 => "Conflict",
        413 => "Payload Too Large",
        429 => "Too Many Requests",
        431 => "Request Header Fields Too Large",
        503 => "Service Unavailable",
        _ => "Internal Server Error",
    };
    let mut out = format!(
        "HTTP/1.1 {} {reason}\r\nContent-Length: {}\r\nConnection: close\r\n",
        resp.status,
        resp.body.len()
    )
    .into_bytes();
    for (k, v) in &resp.headers {
        out.extend_from_slice(k.as_bytes());
        out.extend_from_slice(b": ");
        out.extend_from_slice(v.as_bytes());
        out.extend_from_slice(b"\r\n");
    }
    out.extend_from_slice(b"\r\n");
    out.extend_from_slice(&resp.body);
    out
}

fn deserialize_axis_flexible<'de, D>(deserializer: D) -> Result<Axis, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let val = serde_json::Value::deserialize(deserializer)?;
    if let Ok(axis) = serde_json::from_value::<Axis>(val.clone()) {
        return Ok(axis);
    }
    if let Some(s) = val.as_str() {
        return match s.trim().to_ascii_uppercase().as_str() {
            "X" => Ok(Axis::X),
            "Y" => Ok(Axis::Y),
            "Z" => Ok(Axis::Z),
            _ => Err(serde::de::Error::custom("axe inconnu (X, Y ou Z attendu)")),
        };
    }
    Err(serde::de::Error::custom("axe JSON invalide"))
}

fn deserialize_z_surface_flexible<'de, D>(deserializer: D) -> Result<ZReferenceSurface, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let val = serde_json::Value::deserialize(deserializer)?;
    if let Ok(surf) = serde_json::from_value::<ZReferenceSurface>(val.clone()) {
        return Ok(surf);
    }
    if let Some(s) = val.as_str() {
        let lower = s.trim().to_ascii_lowercase();
        let candidates: &[&str] = if lower.contains("spoil")
            || lower.contains("martyr")
            || lower.contains("bed")
            || lower.contains("table")
        {
            &["spoilboard", "Spoilboard", "machine_bed", "MachineBed"]
        } else if lower.contains("stock") || lower.contains("material") || lower.contains("brut") {
            &["stock_top", "StockTop", "material_top", "MaterialTop"]
        } else {
            &[]
        };
        for cand in candidates {
            if let Ok(surf) = serde_json::from_value::<ZReferenceSurface>(
                serde_json::Value::String((*cand).to_owned()),
            ) {
                return Ok(surf);
            }
        }
    }
    Err(serde::de::Error::custom("surface de référence Z invalide"))
}

struct WorkshopCaMaterial {
    cert_pem: String,
    cert_der: CertificateDer<'static>,
    fingerprint_sha256: String,
    signer_cert: Certificate,
    key_pair: KeyPair,
}

struct LeafCertMaterial {
    cert_der: CertificateDer<'static>,
    key_der: PrivateKeyDer<'static>,
    fingerprint_sha256: String,
}

fn build_ca_params_for_key(key_pair: &KeyPair) -> CertificateParams {
    let mut params = CertificateParams::default();
    params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    params.key_usages = vec![
        KeyUsagePurpose::KeyCertSign,
        KeyUsagePurpose::CrlSign,
        KeyUsagePurpose::DigitalSignature,
    ];
    let mut dn = DistinguishedName::new();
    dn.push(DnType::CommonName, "FabSBP Workshop Local Root CA");
    dn.push(DnType::OrganizationName, "FabSBP");
    params.distinguished_name = dn;
    params.not_before = date_time_ymd(2024, 1, 1);
    params.not_after = date_time_ymd(2036, 1, 1);

    let digest = Sha256::digest(key_pair.public_key_raw());
    let mut serial = [0_u8; 16];
    serial.copy_from_slice(&digest[..16]);
    serial[0] &= 0x7f;
    serial[0] |= 0x01;
    params.serial_number = Some(SerialNumber::from_slice(&serial));
    params
}

fn load_or_create_workshop_ca(tls_dir: &Path) -> Result<WorkshopCaMaterial, DaemonError> {
    ensure_private_dir(tls_dir)?;
    let cert_path = tls_dir.join(CA_CERT_FILENAME);
    let key_path = tls_dir.join(CA_KEY_FILENAME);

    if cert_path.is_file() && key_path.is_file() {
        enforce_private_file_mode(&key_path)?;
        let cert_pem = fs::read_to_string(&cert_path)
            .map_err(|e| DaemonError::Ipc(format!("lecture certificat Root CA impossible: {e}")))?;
        let key_pem = fs::read_to_string(&key_path)
            .map_err(|e| DaemonError::Ipc(format!("lecture clé Root CA impossible: {e}")))?;
        let key_pair = KeyPair::from_pem(&key_pem)
            .map_err(|e| DaemonError::Ipc(format!("clé privée Root CA invalide: {e}")))?;
        let cert_der_bytes = decode_pem_certificate_der(&cert_pem)?;
        let fingerprint_sha256 = sha256_hex(&cert_der_bytes);
        let signer_params = build_ca_params_for_key(&key_pair);
        let signer_cert = signer_params.self_signed(&key_pair).map_err(|e| {
            DaemonError::Ipc(format!("reconstruction signataire CA impossible: {e}"))
        })?;
        return Ok(WorkshopCaMaterial {
            cert_pem,
            cert_der: CertificateDer::from(cert_der_bytes),
            fingerprint_sha256,
            signer_cert,
            key_pair,
        });
    }

    let key_pair = KeyPair::generate()
        .map_err(|e| DaemonError::Ipc(format!("génération clé Root CA impossible: {e}")))?;
    let params = build_ca_params_for_key(&key_pair);
    let ca_cert = params
        .self_signed(&key_pair)
        .map_err(|e| DaemonError::Ipc(format!("auto-signature Root CA impossible: {e}")))?;
    let cert_pem = ca_cert.pem();
    let key_pem = key_pair.serialize_pem();
    let cert_der_bytes = ca_cert.der().as_ref().to_vec();
    let fingerprint_sha256 = sha256_hex(&cert_der_bytes);

    write_private_file(&key_path, key_pem.as_bytes())?;
    fs::write(&cert_path, cert_pem.as_bytes())
        .map_err(|e| DaemonError::Ipc(format!("écriture certificat Root CA impossible: {e}")))?;

    Ok(WorkshopCaMaterial {
        cert_pem,
        cert_der: CertificateDer::from(cert_der_bytes),
        fingerprint_sha256,
        signer_cert: ca_cert,
        key_pair,
    })
}

fn generate_leaf_server_cert(
    ca: &WorkshopCaMaterial,
    lan_ipv4s: &[Ipv4Addr],
) -> Result<LeafCertMaterial, DaemonError> {
    let mut params = CertificateParams::default();
    params.is_ca = IsCa::NoCa;
    params.key_usages = vec![KeyUsagePurpose::DigitalSignature];
    params.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];

    let mut dn = DistinguishedName::new();
    dn.push(DnType::CommonName, "FabSBP Local Pendant");
    dn.push(DnType::OrganizationName, "FabSBP");
    params.distinguished_name = dn;

    let now_secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(1_735_689_600, |d| d.as_secs());
    let (y0, m0, d0) = unix_secs_to_ymd(now_secs.saturating_sub(86_400));
    let (y1, m1, d1) = unix_secs_to_ymd(now_secs.saturating_add(30 * 86_400));
    params.not_before = date_time_ymd(y0, m0, d0);
    params.not_after = date_time_ymd(y1, m1, d1);

    let localhost_dns = "localhost"
        .try_into()
        .map_err(|e| DaemonError::Ipc(format!("SAN DNS localhost invalide: {e}")))?;
    let mut sans = vec![
        SanType::DnsName(localhost_dns),
        SanType::IpAddress(IpAddr::V4(Ipv4Addr::LOCALHOST)),
        SanType::IpAddress(IpAddr::V6(Ipv6Addr::LOCALHOST)),
    ];
    for &ip in lan_ipv4s {
        let entry = SanType::IpAddress(IpAddr::V4(ip));
        if !sans.contains(&entry) {
            sans.push(entry);
        }
    }
    params.subject_alt_names = sans;

    let leaf_key = KeyPair::generate()
        .map_err(|e| DaemonError::Ipc(format!("génération clé TLS session impossible: {e}")))?;
    let leaf_cert = params
        .signed_by(&leaf_key, &ca.signer_cert, &ca.key_pair)
        .map_err(|e| DaemonError::Ipc(format!("signature certificat feuille impossible: {e}")))?;

    let cert_der_bytes = leaf_cert.der().as_ref().to_vec();
    let fingerprint_sha256 = sha256_hex(&cert_der_bytes);
    let key_der = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(leaf_key.serialize_der()));

    Ok(LeafCertMaterial {
        cert_der: CertificateDer::from(cert_der_bytes),
        key_der,
        fingerprint_sha256,
    })
}

#[allow(deprecated)]
fn build_rustls_server_config(
    leaf_cert: &CertificateDer<'static>,
    ca_cert: &CertificateDer<'static>,
    leaf_key: PrivateKeyDer<'static>,
) -> Result<rustls::ServerConfig, DaemonError> {
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let mut cfg = rustls::ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|e| DaemonError::Ipc(format!("versions TLS rustls invalides: {e}")))?
        .with_no_client_auth()
        .with_single_cert(vec![leaf_cert.clone(), ca_cert.clone()], leaf_key)
        .map_err(|e| DaemonError::Ipc(format!("configuration certificat TLS invalide: {e}")))?;
    cfg.alpn_protocols = vec![b"http/1.1".to_vec()];
    Ok(cfg)
}

fn ensure_private_dir(dir: &Path) -> Result<(), DaemonError> {
    fs::create_dir_all(dir)
        .map_err(|e| DaemonError::Ipc(format!("création dossier TLS impossible: {e}")))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(dir, fs::Permissions::from_mode(0o700)).map_err(|e| {
            DaemonError::Ipc(format!("permissions 0700 dossier TLS impossibles: {e}"))
        })?;
    }
    Ok(())
}

fn write_private_file(path: &Path, contents: &[u8]) -> Result<(), DaemonError> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
        let mut file = fs::OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .mode(0o600)
            .open(path)
            .map_err(|e| DaemonError::Ipc(format!("création clé privée TLS impossible: {e}")))?;
        file.write_all(contents)
            .map_err(|e| DaemonError::Ipc(format!("écriture clé privée TLS impossible: {e}")))?;
        file.flush()
            .map_err(|e| DaemonError::Ipc(format!("sync clé privée TLS impossible: {e}")))?;
        fs::set_permissions(path, fs::Permissions::from_mode(0o600)).map_err(|e| {
            DaemonError::Ipc(format!("permissions 0600 clé privée TLS impossibles: {e}"))
        })?;
    }
    #[cfg(not(unix))]
    {
        fs::write(path, contents)
            .map_err(|e| DaemonError::Ipc(format!("écriture clé privée TLS impossible: {e}")))?;
    }
    Ok(())
}

fn enforce_private_file_mode(path: &Path) -> Result<(), DaemonError> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o600)).map_err(|e| {
            DaemonError::Ipc(format!("permissions 0600 clé privée TLS impossibles: {e}"))
        })?;
    }
    #[cfg(not(unix))]
    {
        let _ = path;
    }
    Ok(())
}

fn decode_pem_certificate_der(pem: &str) -> Result<Vec<u8>, DaemonError> {
    let begin_tag = "-----BEGIN CERTIFICATE-----";
    let end_tag = "-----END CERTIFICATE-----";
    let start = pem
        .find(begin_tag)
        .ok_or_else(|| DaemonError::Ipc("en-tête PEM certificat introuvable".to_owned()))?
        + begin_tag.len();
    let rest = &pem[start..];
    let end = rest
        .find(end_tag)
        .ok_or_else(|| DaemonError::Ipc("pied PEM certificat introuvable".to_owned()))?;
    base64_decode_filtered(&rest[..end])
        .ok_or_else(|| DaemonError::Ipc("base64 PEM certificat invalide".to_owned()))
}

fn base64_decode_filtered(input: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(input.len() * 3 / 4);
    let mut quad = [0_u8; 4];
    let mut qlen = 0_usize;
    let mut pad = 0_usize;

    for b in input.bytes() {
        if b.is_ascii_whitespace() {
            continue;
        }
        let val = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => {
                pad += 1;
                0
            }
            _ => return None,
        };
        if pad > 0 && b != b'=' {
            return None;
        }
        quad[qlen] = val;
        qlen += 1;
        if qlen == 4 {
            out.push((quad[0] << 2) | (quad[1] >> 4));
            if pad < 2 {
                out.push((quad[1] << 4) | (quad[2] >> 2));
            }
            if pad == 0 {
                out.push((quad[2] << 6) | quad[3]);
            }
            qlen = 0;
            if pad > 0 {
                break;
            }
        }
    }
    if qlen != 0 {
        return None;
    }
    Some(out)
}

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    hex_encode(&digest)
}

fn hex_encode(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut s = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        s.push(char::from(HEX[usize::from(b >> 4)]));
        s.push(char::from(HEX[usize::from(b & 0x0f)]));
    }
    s
}

fn generate_session_password() -> Result<String, DaemonError> {
    let mut raw = [0_u8; 12];
    getrandom::getrandom(&mut raw).map_err(|e| {
        DaemonError::Ipc(format!("génération mot de passe aléatoire impossible: {e}"))
    })?;
    let mut out = String::with_capacity(14);
    for (idx, &byte) in raw.iter().enumerate() {
        if idx == 4 || idx == 8 {
            out.push('-');
        }
        let ch = PASSWORD_ALPHABET[usize::from(byte & 31)];
        out.push(char::from(ch));
    }
    Ok(out)
}

fn random_hex_token(byte_len: usize) -> Result<String, DaemonError> {
    let mut buf = vec![0_u8; byte_len];
    getrandom::getrandom(&mut buf)
        .map_err(|e| DaemonError::Ipc(format!("CSPRNG indisponible: {e}")))?;
    Ok(hex_encode(&buf))
}

fn constant_time_eq_password(expected: &str, provided: &str) -> bool {
    const FIXED: usize = 64;
    let exp_bytes = expected.as_bytes();
    let prov_bytes = provided.as_bytes();
    let mut exp_buf = [0_u8; FIXED];
    let mut prov_buf = [0_u8; FIXED];
    for (i, slot) in exp_buf.iter_mut().enumerate() {
        if i < exp_bytes.len() {
            *slot = exp_bytes[i];
        }
    }
    for (i, slot) in prov_buf.iter_mut().enumerate() {
        if i < prov_bytes.len() {
            *slot = prov_bytes[i];
        }
    }
    let mut diff = exp_bytes.len() ^ prov_bytes.len();
    diff |=
        usize::from(exp_bytes.is_empty() || exp_bytes.len() > FIXED || prov_bytes.len() > FIXED);
    for i in 0..FIXED {
        diff |= usize::from(exp_buf[i] ^ prov_buf[i]);
    }
    diff == 0
}

fn constant_time_eq_bytes(a: &[u8], b: &[u8]) -> bool {
    let max_len = a.len().max(b.len());
    let mut diff = a.len() ^ b.len();
    diff |= usize::from(a.is_empty());
    for i in 0..max_len {
        let av = a.get(i).copied().unwrap_or(0);
        let bv = b.get(i).copied().unwrap_or(0);
        diff |= usize::from(av ^ bv);
    }
    diff == 0
}

pub(crate) fn detect_lan_ipv4s() -> Vec<Ipv4Addr> {
    let mut found = Vec::new();
    let mut push_unique = |ip: Ipv4Addr| {
        if !ip.is_loopback() && !ip.is_unspecified() && !ip.is_broadcast() && !found.contains(&ip) {
            found.push(ip);
        }
    };

    // 1. Enumerate ALL active local IPv4 interfaces (`ifconfig` on macOS/BSD, `ip -4 addr` on Linux)
    //    so isolated workshop Wi-Fi subnets without a default Internet gateway or multi-NIC hosts
    //    can be presented to the operator before binding one address.
    for (bin, args) in [
        ("ifconfig", &[][..]),
        ("ip", &["-4", "-o", "addr", "show"][..]),
    ] {
        if let Ok(output) = std::process::Command::new(bin).args(args).output() {
            if output.status.success() {
                let stdout = String::from_utf8_lossy(&output.stdout);
                for token_pair in stdout.split_whitespace().collect::<Vec<_>>().windows(2) {
                    if token_pair[0] == "inet" {
                        let candidate = token_pair[1]
                            .split('/')
                            .next()
                            .unwrap_or("")
                            .trim_start_matches("addr:");
                        if let Ok(ip) = candidate.parse::<Ipv4Addr>() {
                            push_unique(ip);
                        }
                    }
                }
            }
        }
    }

    // Prioritize RFC1918 private LAN addresses ahead of link-local `169.254.x.x`.
    found.sort_by_key(|ip| u8::from(ip.is_link_local()));
    found
}

fn normalize_locale(locale: &str) -> String {
    if locale.trim().to_ascii_lowercase().starts_with("en") {
        "en".to_owned()
    } else {
        "fr".to_owned()
    }
}

fn normalize_units(units: &str) -> String {
    if units.trim().to_ascii_lowercase().starts_with("in") {
        "in".to_owned()
    } else {
        "mm".to_owned()
    }
}

fn sanitize_device_label(explicit: Option<&str>, user_agent: Option<&str>) -> String {
    let candidate = explicit
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or_else(|| user_agent.map(str::trim).filter(|s| !s.is_empty()))
        .unwrap_or("Mobile Atelier");
    let cleaned: String = candidate
        .chars()
        .filter(|c| !c.is_control())
        .take(48)
        .collect();
    if cleaned.trim().is_empty() {
        "Mobile Atelier".to_owned()
    } else {
        cleaned
    }
}

pub(crate) fn current_epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

/// Convert Unix timestamp seconds to `(year, month, day)` in UTC (Howard Hinnant algorithm).
fn unix_secs_to_ymd(secs: u64) -> (i32, u8, u8) {
    let days = i64::try_from(secs / 86_400).unwrap_or(20_000);
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let day_of_era = z - era * 146_097;
    let yoe = (day_of_era - day_of_era / 1460 + day_of_era / 36524 - day_of_era / 146_096) / 365;
    let y = yoe + era * 400;
    let day_of_year = day_of_era - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * day_of_year + 2) / 153;
    let d = day_of_year - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year_i64 = if m <= 2 { y + 1 } else { y };
    let year = i32::try_from(year_i64).unwrap_or(2026);
    let month = u8::try_from(m).unwrap_or(1);
    let day = u8::try_from(d).unwrap_or(1);
    (year, month, day)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closing_session_with_a_queued_stop_blocks_workstation_jog_until_delivery() {
        use crate::{DaemonRequest, DaemonRequestEnvelope, MachineDaemon, IPC_PROTOCOL_VERSION};

        let directory =
            std::env::temp_dir().join(format!("fabsbp-pending-stop-{}", std::process::id()));
        let daemon = MachineDaemon::new_offline().into_shared();
        let mut machine = daemon.lock().unwrap();
        machine.set_remote_tls_dir(directory.clone());
        let (_, password) = machine
            .remote
            .start_session_in_memory_for_test(60, "fr", "mm")
            .unwrap();
        let shared = Arc::clone(&machine.remote.running.as_ref().unwrap().shared);
        let post = |path: &str, headers: &str, body: &str| {
            format!("POST {path} HTTP/1.1\r\nHost: localhost:8443\r\nOrigin: https://localhost:8443\r\n{headers}Content-Length: {}\r\n\r\n{body}", body.len())
        };
        let login = handle_raw_http_bytes(
            &shared,
            post(
                "/api/auth/login",
                "",
                &serde_json::json!({"password":password}).to_string(),
            )
            .as_bytes(),
        );
        assert_eq!(login.status, 200);
        let cookie = login
            .headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case("set-cookie"))
            .unwrap()
            .1
            .split(';')
            .next()
            .unwrap();
        let body: serde_json::Value = serde_json::from_slice(&login.body).unwrap();
        let token = body["csrf_token"].as_str().unwrap();
        let stop = post(
            "/api/job/stop",
            &format!("Cookie: {cookie}\r\nX-FabSBP-CSRF: {token}\r\n"),
            "{}",
        );
        let sender = thread::spawn(move || handle_raw_http_bytes(&shared, stop.as_bytes()).status);
        let deadline = Instant::now() + Duration::from_secs(2);
        while !machine.remote.job_stop_pending() {
            assert!(
                Instant::now() < deadline,
                "Stop failed to reach fast admission"
            );
            thread::yield_now();
        }
        let request = |payload| DaemonRequestEnvelope {
            protocol_version: IPC_PROTOCOL_VERSION,
            request_id: 1,
            payload,
        };
        machine
            .handle_request(&request(DaemonRequest::RemoteStopSession))
            .unwrap();
        let jog = request(DaemonRequest::SimManualJog {
            dx_mm: 1.0,
            dy_mm: 0.0,
            dz_mm: 0.0,
            speed_mm_s: None,
        });
        assert!(machine
            .handle_request(&jog)
            .unwrap_err()
            .to_string()
            .contains("arrêt mobile en cours"));
        drop(machine);
        assert_eq!(sender.join().unwrap(), 200);
        assert!(daemon.lock().unwrap().handle_request(&jog).is_ok());
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    #[allow(deprecated)]
    fn workshop_tls_verifies_the_selected_address_in_memory() {
        let path = std::env::temp_dir().join(format!("fabsbp-tls-memory-{}", std::process::id()));
        let ca = load_or_create_workshop_ca(&path).unwrap();
        let exported = decode_pem_certificate_der(&ca.cert_pem).unwrap();
        let address = Ipv4Addr::new(192, 0, 2, 1);
        let leaf = generate_leaf_server_cert(&ca, &[address]).unwrap();
        let server_config =
            build_rustls_server_config(&leaf.cert_der, &ca.cert_der, leaf.key_der).unwrap();
        let mut roots = rustls::RootCertStore::empty();
        roots.add(CertificateDer::from(exported)).unwrap();
        let client_config = rustls::ClientConfig::builder_with_provider(Arc::new(
            rustls::crypto::ring::default_provider(),
        ))
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_root_certificates(roots)
        .with_no_client_auth();
        let mut client =
            rustls::ClientConnection::new(Arc::new(client_config), IpAddr::V4(address).into())
                .unwrap();
        let mut server = rustls::ServerConnection::new(Arc::new(server_config)).unwrap();
        for _ in 0..8 {
            let mut outbound = Vec::new();
            client.write_tls(&mut outbound).unwrap();
            if !outbound.is_empty() {
                server.read_tls(&mut outbound.as_slice()).unwrap();
                server.process_new_packets().unwrap();
            }
            let mut inbound = Vec::new();
            server.write_tls(&mut inbound).unwrap();
            if !inbound.is_empty() {
                client.read_tls(&mut inbound.as_slice()).unwrap();
                client.process_new_packets().unwrap();
            }
            if !server.is_handshaking() && !client.is_handshaking() {
                break;
            }
        }
        assert!(!server.is_handshaking() && !client.is_handshaking());
        fs::remove_dir_all(path).unwrap();
    }
}
