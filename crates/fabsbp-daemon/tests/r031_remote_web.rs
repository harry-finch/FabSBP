//! Integration and security tests for `R-031` encrypted local mobile remote control.
#![allow(clippy::too_many_lines)]

use fabsbp_core::{Axis, ExecutionLifecycle, Point3Mm, ZReferenceSurface};
use fabsbp_daemon::remote_web::{
    RemoteActiveController, RemoteDaemonTarget, RemoteHttpTestResponse, RemoteMobileStateDto,
    RemoteWebController,
};
use fabsbp_daemon::{
    DaemonRequest, DaemonRequestEnvelope, DaemonResponse, MachineDaemon, IPC_PROTOCOL_VERSION,
};
use fabsbp_protocol::live_manual::{JogLeaseState, LiveStopHandle, WorkerArbitration};
use rustls::pki_types::{CertificateDer, ServerName};
use serde_json::Value;
use std::collections::HashMap;
use std::fs;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

static TEMP_COUNTER: AtomicUsize = AtomicUsize::new(1);

struct TempTlsDir {
    path: PathBuf,
}

impl TempTlsDir {
    fn new(prefix: &str) -> Self {
        let seq = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let pid = std::process::id();
        let path = std::env::temp_dir().join(format!("fabsbp-r031-{prefix}-{pid}-{stamp}-{seq}"));
        Self { path }
    }
}

impl Drop for TempTlsDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

/// Deterministic fake `RemoteDaemonTarget` for testing every safety invariant in isolation.
#[allow(clippy::struct_excessive_bools)]
struct FakeRemoteTarget {
    pos_mm: Point3Mm,
    lifecycle: ExecutionLifecycle,
    pause_requested: bool,
    z_trusted: bool,
    z_surface: Option<ZReferenceSurface>,
    target_z_surface: ZReferenceSurface,
    expected_job_z_surface: ZReferenceSurface,
    loaded_job_name: Option<String>,
    probe_context_hash: String,
    observation_age: Option<u64>,
    step_calls: usize,
    hold_starts: usize,
    hold_renews: usize,
    stop_motion_calls: usize,
    stop_job_calls: usize,
    pause_calls: usize,
    probe_starts: usize,
    next_lease_id: u64,
    active_hold: Option<(u64, Axis, i8)>,
    pending_probe: Option<(u64, ZReferenceSurface, Instant)>,
    live_stop_registry: Arc<Mutex<Option<LiveStopHandle>>>,
}

impl FakeRemoteTarget {
    fn new() -> Self {
        Self {
            pos_mm: Point3Mm::default(),
            lifecycle: ExecutionLifecycle::Idle,
            pause_requested: false,
            z_trusted: false,
            z_surface: None,
            target_z_surface: ZReferenceSurface::StockTop,
            expected_job_z_surface: ZReferenceSurface::StockTop,
            loaded_job_name: None,
            probe_context_hash: "ctx-initial-001".to_owned(),
            observation_age: Some(0),
            step_calls: 0,
            hold_starts: 0,
            hold_renews: 0,
            stop_motion_calls: 0,
            stop_job_calls: 0,
            pause_calls: 0,
            probe_starts: 0,
            next_lease_id: 100,
            active_hold: None,
            pending_probe: None,
            live_stop_registry: Arc::new(Mutex::new(None)),
        }
    }

    fn advance_probe(&mut self) {
        if let Some((_, surf, started)) = self.pending_probe {
            if started.elapsed() >= Duration::from_millis(240) {
                self.pending_probe = None;
                self.z_trusted = true;
                self.z_surface = Some(surf);
            }
        }
    }
}

impl RemoteDaemonTarget for FakeRemoteTarget {
    fn remote_mobile_state(
        &mut self,
        locale: &str,
        display_units: &str,
        active_controller: RemoteActiveController,
    ) -> RemoteMobileStateDto {
        self.advance_probe();
        RemoteMobileStateDto {
            server_epoch_ms: 1_765_000_000_000,
            telemetry_age_ms: self.observation_age,
            control_epoch: 0,
            active_probe_id: None,
            live_mode: false,
            connected: true,
            authority_level: 0,
            locale: locale.to_owned(),
            display_units: display_units.to_owned(),
            machine_pos_mm: self.pos_mm,
            work_pos_mm: self.pos_mm,
            position_provenance: "simulated".to_owned(),
            xy_homed: true,
            xy_origin_trusted: true,
            z_reference_trusted: self.z_trusted,
            z_reference_surface: self.z_surface,
            target_z_surface: self.target_z_surface,
            expected_job_z_surface: self.expected_job_z_surface,
            z_plate_enabled: true,
            z_plate_thickness_mm: Some(3.175),
            lifecycle: self.lifecycle,
            moving: self.active_hold.is_some() || self.pending_probe.is_some(),
            pause_requested: self.pause_requested,
            has_alarm: false,
            alarm_message: None,
            loaded_job_name: self.loaded_job_name.clone(),
            probe_context_hash: self.probe_context_hash.clone(),
            active_controller,
        }
    }

    fn remote_step_jog(&mut self, axis: Axis, step_mm: f64) -> Result<(), String> {
        self.advance_probe();
        if !step_mm.is_finite() || step_mm.abs() < 1e-6 || step_mm.abs() > 50.0 {
            return Err("pas hors bornes".to_owned());
        }
        if matches!(
            self.lifecycle,
            ExecutionLifecycle::Running
                | ExecutionLifecycle::PauseRequested
                | ExecutionLifecycle::PauseConfirmed
        ) {
            return Err("jog interdit pendant programme".to_owned());
        }
        self.step_calls += 1;
        match axis {
            Axis::X => self.pos_mm.x += step_mm,
            Axis::Y => self.pos_mm.y += step_mm,
            Axis::Z => self.pos_mm.z += step_mm,
        }
        Ok(())
    }

    fn remote_start_hold_jog(&mut self, axis: Axis, dir: i8) -> Result<u64, String> {
        self.advance_probe();
        if matches!(
            self.lifecycle,
            ExecutionLifecycle::Running
                | ExecutionLifecycle::PauseRequested
                | ExecutionLifecycle::PauseConfirmed
        ) {
            return Err("maintien interdit pendant programme".to_owned());
        }
        self.hold_starts += 1;
        let id = self.next_lease_id;
        self.next_lease_id += 1;
        self.active_hold = Some((id, axis, dir));
        Ok(id)
    }

    fn remote_renew_hold_jog(&mut self, lease_id: u64) -> Result<bool, String> {
        self.hold_renews += 1;
        Ok(self.active_hold.is_some_and(|(id, _, _)| id == lease_id))
    }

    fn remote_observation_age_ms(&self) -> Option<u64> {
        self.observation_age
    }
    fn remote_operation_id(&mut self) -> Option<u64> {
        self.advance_probe();
        self.pending_probe.map(|(id, _, _)| id)
    }
    fn remote_stop_motion(&mut self, _already: bool) {
        self.stop_motion_calls += 1;
        self.active_hold = None;
        self.pending_probe = None;
    }

    fn remote_start_z_probe(
        &mut self,
        target_surface: ZReferenceSurface,
        observed_surface: ZReferenceSurface,
        plate_confirmed: bool,
        clip_confirmed: bool,
        expected_context_hash: &str,
    ) -> Result<u64, String> {
        self.advance_probe();
        if !plate_confirmed || !clip_confirmed {
            return Err("cale et pince requises".to_owned());
        }
        if target_surface != observed_surface {
            return Err("discordance surface observée".to_owned());
        }
        if self.loaded_job_name.is_some() && target_surface != self.expected_job_z_surface {
            return Err("discordance surface programme".to_owned());
        }
        if expected_context_hash != self.probe_context_hash {
            return Err("contexte modifié".to_owned());
        }
        if matches!(
            self.lifecycle,
            ExecutionLifecycle::Running
                | ExecutionLifecycle::PauseRequested
                | ExecutionLifecycle::PauseConfirmed
        ) {
            return Err("palpage interdit pendant programme".to_owned());
        }
        self.probe_starts += 1;
        let id = u64::try_from(self.probe_starts).unwrap_or(1);
        self.pending_probe = Some((id, target_surface, Instant::now()));
        Ok(id)
    }

    fn remote_request_pause(&mut self) -> Result<(), String> {
        if self.lifecycle != ExecutionLifecycle::Running {
            return Err("aucun programme actif à mettre en pause".to_owned());
        }
        self.pause_calls += 1;
        self.pause_requested = true;
        self.lifecycle = ExecutionLifecycle::PauseRequested;
        Ok(())
    }

    fn remote_request_stop(&mut self, already: bool) {
        if !already {
            if let Some(handle) = self.live_stop_registry.lock().unwrap().as_ref() {
                handle.trigger_stop();
            }
        }
        self.stop_job_calls += 1;
        self.active_hold = None;
        self.pending_probe = None;
        if matches!(
            self.lifecycle,
            ExecutionLifecycle::Running
                | ExecutionLifecycle::PauseRequested
                | ExecutionLifecycle::PauseConfirmed
        ) {
            self.lifecycle = ExecutionLifecycle::Aborted;
        }
    }
}

fn setup_fake_controller(
    prefix: &str,
) -> (
    TempTlsDir,
    Arc<Mutex<FakeRemoteTarget>>,
    RemoteWebController,
) {
    let dir = TempTlsDir::new(prefix);
    let target = Arc::new(Mutex::new(FakeRemoteTarget::new()));
    let weak: std::sync::Weak<Mutex<dyn RemoteDaemonTarget>> = Arc::downgrade(&target) as _;
    let mut controller = RemoteWebController::new(dir.path.clone());
    controller.bind_daemon(weak, Arc::clone(&target.lock().unwrap().live_stop_registry));
    (dir, target, controller)
}

fn build_raw_http(method: &str, path: &str, headers: &[(&str, &str)], body: &str) -> Vec<u8> {
    let mut s = format!("{method} {path} HTTP/1.1\r\n");
    let has_host = headers.iter().any(|(k, _)| k.eq_ignore_ascii_case("Host"));
    if !has_host {
        s.push_str("Host: 127.0.0.1:8443\r\n");
    }
    for (k, v) in headers {
        s.push_str(k);
        s.push_str(": ");
        s.push_str(v);
        s.push_str("\r\n");
    }
    if !body.is_empty() || method == "POST" {
        use std::fmt::Write as _;
        let _ = write!(s, "Content-Length: {}\r\n", body.len());
    }
    s.push_str("\r\n");
    s.push_str(body);
    s.into_bytes()
}

fn extract_cookie_pair(resp: &RemoteHttpTestResponse) -> String {
    let set_cookie = resp
        .header("Set-Cookie")
        .expect("Set-Cookie header expected on login");
    assert!(set_cookie.contains("HttpOnly"), "cookie must be HttpOnly");
    assert!(set_cookie.contains("Secure"), "cookie must be Secure");
    assert!(
        set_cookie.contains("SameSite=Strict"),
        "cookie must be SameSite=Strict"
    );
    assert!(set_cookie.contains("Path=/"), "cookie must have Path=/");
    set_cookie
        .split(';')
        .next()
        .expect("cookie key=value")
        .trim()
        .to_owned()
}

fn login_in_memory(ctrl: &RemoteWebController, password: &str, label: &str) -> (String, String) {
    let body = serde_json::json!({
        "password": password,
        "device_label": label,
    })
    .to_string();
    let raw = build_raw_http(
        "POST",
        "/api/auth/login",
        &[("Origin", "https://127.0.0.1:8443")],
        &body,
    );
    let resp = ctrl.handle_http_request_for_test(&raw);
    assert_eq!(resp.status, 200, "login failed: {}", resp.body_text());
    let cookie = extract_cookie_pair(&resp);
    let json: Value = resp.json().expect("login json");
    let csrf = json["csrf_token"]
        .as_str()
        .expect("csrf_token string")
        .to_owned();
    (cookie, csrf)
}

fn authed_post(
    ctrl: &RemoteWebController,
    path: &str,
    cookie: &str,
    csrf: &str,
    payload: &Value,
) -> RemoteHttpTestResponse {
    let body = payload.to_string();
    let epoch = if matches!(
        path,
        "/api/jog/step" | "/api/jog/hold/start" | "/api/probe-z"
    ) {
        authed_get_state(ctrl, cookie).control_epoch.to_string()
    } else {
        String::new()
    };
    let raw = build_raw_http(
        "POST",
        path,
        &[
            ("Origin", "https://127.0.0.1:8443"),
            ("Cookie", cookie),
            ("X-FabSBP-CSRF", csrf),
            ("X-FabSBP-Control-Epoch", &epoch),
        ],
        &body,
    );
    ctrl.handle_http_request_for_test(&raw)
}

fn authed_get_state(ctrl: &RemoteWebController, cookie: &str) -> RemoteMobileStateDto {
    let raw = build_raw_http("GET", "/api/state", &[("Cookie", cookie)], "");
    let resp = ctrl.handle_http_request_for_test(&raw);
    assert_eq!(resp.status, 200, "state failed: {}", resp.body_text());
    assert!(
        resp.header("X-FabSBP-CSRF").is_some(),
        "GET /api/state should refresh CSRF header for reconnects"
    );
    resp.json().expect("RemoteMobileStateDto JSON")
}

#[test]
fn closed_by_default_and_unauthenticated_surface_leaks_zero_machine_data() {
    let (_dir, target, mut ctrl) = setup_fake_controller("closed-default");
    target.lock().expect("lock").pos_mm = Point3Mm {
        x: 123.45,
        y: 67.89,
        z: -4.2,
    };
    target.lock().expect("lock").loaded_job_name = Some("secret-cabinet-part.sbp".to_owned());

    // Closed before start_session.
    let initial = ctrl.status();
    assert!(!initial.active);
    assert!(initial.listen_port.is_none());
    assert!(initial.listen_urls.is_empty());
    assert_eq!(initial.active_controller, RemoteActiveController::Desktop);

    let pre_api = ctrl.handle_http_request_for_test(&build_raw_http("GET", "/api/state", &[], ""));
    assert_eq!(pre_api.status, 401);

    // Start session: password must never appear in status DTO, URLs, or HTML shell.
    let (status, password) = ctrl
        .start_session_in_memory_for_test(60, "en", "in")
        .expect("start in-memory session");
    assert!(status.active);
    assert_eq!(password.len(), 14);
    let status_json = serde_json::to_string(&status).expect("serialize status");
    assert!(
        !status_json.contains(&password),
        "password leaked into RemoteSessionStatusDto"
    );
    for url in &status.listen_urls {
        assert!(!url.contains(&password), "password leaked into URL");
    }

    // Unauthenticated GET / serves static login shell with zero machine coordinates or job names.
    let shell_resp = ctrl.handle_http_request_for_test(&build_raw_http("GET", "/", &[], ""));
    assert_eq!(shell_resp.status, 200);
    let html = shell_resp.body_text();
    assert!(html.contains("FabSBP"));
    assert!(html.contains("STALE_LIMIT_MS = 1500"));
    assert!(html.contains("HOLD_RENEW_MS = 120"));
    assert!(html.contains("R-041"));
    assert!(html.contains("aucun renvoi automatique"));
    assert!(html.contains("no automatic retry"));
    assert!(!html.contains("123.45"));
    assert!(!html.contains("secret-cabinet-part.sbp"));
    assert!(!html.contains(&password));

    // Secret in query string is rejected.
    let query_leak = ctrl.handle_http_request_for_test(&build_raw_http(
        "GET",
        &format!("/api/state?password={password}"),
        &[],
        "",
    ));
    assert_eq!(query_leak.status, 400);

    // Every /api/* route other than POST /api/auth/login returns 401 without auth.
    for (method, route) in [
        ("GET", "/api/state"),
        ("POST", "/api/auth/logout"),
        ("POST", "/api/jog/step"),
        ("POST", "/api/jog/hold/start"),
        ("POST", "/api/jog/hold/renew"),
        ("POST", "/api/jog/hold/stop"),
        ("POST", "/api/probe-z"),
        ("POST", "/api/job/pause"),
        ("POST", "/api/job/stop"),
        ("POST", "/api/job/start"),
    ] {
        let resp = ctrl.handle_http_request_for_test(&build_raw_http(
            method,
            route,
            &[("Origin", "https://127.0.0.1:8443")],
            "{}",
        ));
        assert_eq!(
            resp.status, 401,
            "expected 401 on unauthed {method} {route}"
        );
    }
    assert_eq!(target.lock().expect("lock").step_calls, 0);
}

#[test]
fn auth_origin_csrf_bruteforce_single_device_and_forbidden_routes() {
    let (_dir, _target, mut ctrl) = setup_fake_controller("auth-security");
    let (_status, password) = ctrl
        .start_session_in_memory_for_test(60, "fr", "mm")
        .expect("start session");

    let login_body = serde_json::json!({ "password": password }).to_string();

    // Missing Origin -> 403.
    let no_origin = ctrl.handle_http_request_for_test(&build_raw_http(
        "POST",
        "/api/auth/login",
        &[],
        &login_body,
    ));
    assert_eq!(no_origin.status, 403);

    // Non-HTTPS or cross-site Origin -> 403.
    for bad_origin in ["http://127.0.0.1:8443", "https://evil.example"] {
        let bad = ctrl.handle_http_request_for_test(&build_raw_http(
            "POST",
            "/api/auth/login",
            &[("Origin", bad_origin)],
            &login_body,
        ));
        assert_eq!(bad.status, 403);
    }

    // Wrong password attempts -> 401 up to 5 failures, then 429 Too Many Requests even with right password.
    let wrong_body = serde_json::json!({ "password": "WRNG-PASS-WORD" }).to_string();
    for _ in 0..5 {
        let r = ctrl.handle_http_request_for_test(&build_raw_http(
            "POST",
            "/api/auth/login",
            &[("Origin", "https://127.0.0.1:8443")],
            &wrong_body,
        ));
        assert_eq!(r.status, 401);
    }
    let locked_out = ctrl.handle_http_request_for_test(&build_raw_http(
        "POST",
        "/api/auth/login",
        &[("Origin", "https://127.0.0.1:8443")],
        &login_body,
    ));
    assert_eq!(locked_out.status, 429);

    // Restart a fresh session -> new password unlocks login.
    let (_st2, password2) = ctrl
        .start_session_in_memory_for_test(60, "fr", "mm")
        .expect("restart session");
    let (cookie1, csrf1) = login_in_memory(&ctrl, &password2, "iPhone Atelier");
    assert_eq!(
        ctrl.status()
            .connected_client
            .expect("connected client")
            .device_label,
        "iPhone Atelier"
    );

    // 2nd mobile device with valid password gets 409 Conflict while 1st holds the session.
    let second_login = ctrl.handle_http_request_for_test(&build_raw_http(
        "POST",
        "/api/auth/login",
        &[("Origin", "https://127.0.0.1:8443")],
        &serde_json::json!({ "password": password2, "device_label": "Tablette 2" }).to_string(),
    ));
    assert_eq!(second_login.status, 409);

    // Missing or wrong CSRF header on authenticated POST -> 403.
    let missing_csrf = ctrl.handle_http_request_for_test(&build_raw_http(
        "POST",
        "/api/jog/step",
        &[("Origin", "https://127.0.0.1:8443"), ("Cookie", &cookie1)],
        r#"{"axis":"X","step_mm":1.0,"request_nonce":"n1"}"#,
    ));
    assert_eq!(missing_csrf.status, 403);

    let wrong_csrf = authed_post(
        &ctrl,
        "/api/jog/step",
        &cookie1,
        "wrong-csrf",
        &serde_json::json!({"axis": "X", "step_mm": 1.0, "request_nonce": "n1"}),
    );
    assert_eq!(wrong_csrf.status, 403);

    // Out-of-scope routes must NOT exist (404).
    for forbidden in [
        "/api/job/start",
        "/api/job/resume",
        "/api/spindle",
        "/api/outputs",
        "/api/home-xy",
        "/api/file",
    ] {
        let resp = authed_post(&ctrl, forbidden, &cookie1, &csrf1, &serde_json::json!({}));
        assert_eq!(resp.status, 404, "route {forbidden} must not be exposed");
    }

    // Logout frees the slot for a 2nd mobile and invalidates old cookie immediately.
    let logout = authed_post(
        &ctrl,
        "/api/auth/logout",
        &cookie1,
        &csrf1,
        &serde_json::json!({}),
    );
    assert_eq!(logout.status, 200);
    let old_state = ctrl.handle_http_request_for_test(&build_raw_http(
        "GET",
        "/api/state",
        &[("Cookie", &cookie1)],
        "",
    ));
    assert_eq!(old_state.status, 401);

    let (_cookie2, _csrf2) = login_in_memory(&ctrl, &password2, "Tablette 2");
    assert_eq!(
        ctrl.status()
            .connected_client
            .expect("second client")
            .device_label,
        "Tablette 2"
    );
}

#[test]
fn step_jog_idempotence_and_hold_jog_lease_takeover_and_watchdog() {
    let (_dir, target, mut ctrl) = setup_fake_controller("jog-lease");
    let (_st, password) = ctrl
        .start_session_in_memory_for_test(60, "fr", "mm")
        .expect("start session");
    let (cookie, csrf) = login_in_memory(&ctrl, &password, "Phone Jog");

    // Step jog idempotence on request_nonce.
    let step_payload = serde_json::json!({
        "axis": "X",
        "step_mm": 5.0,
        "request_nonce": "step-nonce-001"
    });
    let r1 = authed_post(&ctrl, "/api/jog/step", &cookie, &csrf, &step_payload);
    assert_eq!(r1.status, 200);
    let r2 = authed_post(&ctrl, "/api/jog/step", &cookie, &csrf, &step_payload);
    assert_eq!(r2.status, 200);
    let r2_json: Value = r2.json().expect("step replay json");
    assert_eq!(r2_json["deduplicated"], Value::Bool(true));
    {
        let guard = target.lock().expect("lock");
        assert_eq!(guard.step_calls, 1);
        assert!((guard.pos_mm.x - 5.0).abs() < 1e-6);
    }

    // Hold jog start, renew, mismatched gesture refusal, and explicit stop.
    let start1 = authed_post(
        &ctrl,
        "/api/jog/hold/start",
        &cookie,
        &csrf,
        &serde_json::json!({ "axis": "Y", "dir": 1, "gesture_id": "gest-1" }),
    );
    assert_eq!(start1.status, 200);
    let lease_id_1 = start1.json::<Value>().expect("json")["lease_id"]
        .as_u64()
        .expect("lease_id");
    assert_eq!(
        ctrl.status().active_controller,
        RemoteActiveController::Mobile
    );

    let renew_ok = authed_post(
        &ctrl,
        "/api/jog/hold/renew",
        &cookie,
        &csrf,
        &serde_json::json!({ "lease_id": lease_id_1, "gesture_id": "gest-1" }),
    );
    assert_eq!(renew_ok.status, 200);

    // Different finger (gesture_id mismatch) is rejected.
    let renew_other_finger = authed_post(
        &ctrl,
        "/api/jog/hold/renew",
        &cookie,
        &csrf,
        &serde_json::json!({ "lease_id": lease_id_1, "gesture_id": "gest-other-finger" }),
    );
    assert_eq!(renew_other_finger.status, 409);

    let stop1 = authed_post(
        &ctrl,
        "/api/jog/hold/stop",
        &cookie,
        &csrf,
        &serde_json::json!({ "gesture_id": "gest-1" }),
    );
    assert_eq!(stop1.status, 200);
    assert!(target.lock().expect("lock").active_hold.is_none());

    // Replaying hold/start with already consumed gesture_id or pre-stopped gesture_id must fail.
    let replay_start = authed_post(
        &ctrl,
        "/api/jog/hold/start",
        &cookie,
        &csrf,
        &serde_json::json!({ "axis": "Y", "dir": 1, "gesture_id": "gest-1" }),
    );
    assert_eq!(replay_start.status, 409);

    // Out-of-order Wi-Fi race: stop(gest-race) arrives BEFORE delayed start(gest-race).
    let pre_stop = authed_post(
        &ctrl,
        "/api/jog/hold/stop",
        &cookie,
        &csrf,
        &serde_json::json!({ "gesture_id": "gest-race" }),
    );
    assert_eq!(pre_stop.status, 200);
    let late_start = authed_post(
        &ctrl,
        "/api/jog/hold/start",
        &cookie,
        &csrf,
        &serde_json::json!({ "axis": "X", "dir": -1, "gesture_id": "gest-race" }),
    );
    assert_eq!(late_start.status, 409);
    assert!(target.lock().expect("lock").active_hold.is_none());

    // Watchdog 450 ms lease expiry when screen locks / Wi-Fi drops without hold/stop.
    let start2 = authed_post(
        &ctrl,
        "/api/jog/hold/start",
        &cookie,
        &csrf,
        &serde_json::json!({ "axis": "Z", "dir": 1, "gesture_id": "gest-expiry" }),
    );
    assert_eq!(start2.status, 200);
    let lease_id_2 = start2.json::<Value>().expect("json")["lease_id"]
        .as_u64()
        .expect("lease_id");
    assert!(target.lock().expect("lock").active_hold.is_some());

    thread::sleep(Duration::from_millis(580));
    assert!(
        target.lock().expect("lock").active_hold.is_none(),
        "watchdog must stop hold jog after 450 ms lease expiration"
    );

    // Delayed renew arriving after lease expiry must fail and NEVER restart jog.
    let delayed_renew = authed_post(
        &ctrl,
        "/api/jog/hold/renew",
        &cookie,
        &csrf,
        &serde_json::json!({ "lease_id": lease_id_2, "gesture_id": "gest-expiry" }),
    );
    assert_eq!(delayed_renew.status, 409);
    assert!(target.lock().expect("lock").active_hold.is_none());

    // Desktop takeover during active hold jog immediately interrupts mobile motion and returns true.
    let start3 = authed_post(
        &ctrl,
        "/api/jog/hold/start",
        &cookie,
        &csrf,
        &serde_json::json!({ "axis": "X", "dir": 1, "gesture_id": "gest-takeover" }),
    );
    assert_eq!(start3.status, 200);
    let lease_id_3 = start3.json::<Value>().expect("json")["lease_id"]
        .as_u64()
        .expect("lease_id");
    let signaled = ctrl.on_desktop_takeover().expect("owned hold");
    target.lock().unwrap().remote_stop_motion(signaled);
    assert!(ctrl.on_desktop_takeover().is_none());
    assert_eq!(
        ctrl.status().active_controller,
        RemoteActiveController::Desktop
    );
    assert!(target.lock().expect("lock").active_hold.is_none());

    let renew_after_takeover = authed_post(
        &ctrl,
        "/api/jog/hold/renew",
        &cookie,
        &csrf,
        &serde_json::json!({ "lease_id": lease_id_3, "gesture_id": "gest-takeover" }),
    );
    assert_eq!(renew_after_takeover.status, 409);

    // Mobile remains authenticated for read-only observation showing Desktop holds control.
    let st_after = authed_get_state(&ctrl, &cookie);
    assert_eq!(st_after.active_controller, RemoteActiveController::Desktop);
}

#[test]
fn probe_z_r041_refusals_idempotence_and_interruption_prevents_z0_publication() {
    let (_dir, target, mut ctrl) = setup_fake_controller("probe-z");
    let (_st, password) = ctrl
        .start_session_in_memory_for_test(60, "fr", "mm")
        .expect("start session");
    let (cookie, csrf) = login_in_memory(&ctrl, &password, "Phone Probe");
    let state0 = authed_get_state(&ctrl, &cookie);

    // Refusal 1: unconfirmed plate or clip.
    let no_clip = authed_post(
        &ctrl,
        "/api/probe-z",
        &cookie,
        &csrf,
        &serde_json::json!({
            "target_surface": "stock_top",
            "observed_surface": "stock_top",
            "plate_confirmed": true,
            "clip_confirmed": false,
            "expected_context_hash": state0.probe_context_hash,
            "request_nonce": "p-refuse-1"
        }),
    );
    assert_eq!(no_clip.status, 409);

    // Refusal 2: observed_surface mismatch.
    let surface_mismatch = authed_post(
        &ctrl,
        "/api/probe-z",
        &cookie,
        &csrf,
        &serde_json::json!({
            "target_surface": "stock_top",
            "observed_surface": "spoilboard",
            "plate_confirmed": true,
            "clip_confirmed": true,
            "expected_context_hash": state0.probe_context_hash,
            "request_nonce": "p-refuse-2"
        }),
    );
    assert_eq!(surface_mismatch.status, 409);

    // Refusal 3: stale context hash.
    let stale_ctx = authed_post(
        &ctrl,
        "/api/probe-z",
        &cookie,
        &csrf,
        &serde_json::json!({
            "target_surface": "stock_top",
            "observed_surface": "stock_top",
            "plate_confirmed": true,
            "clip_confirmed": true,
            "expected_context_hash": "outdated-hash",
            "request_nonce": "p-refuse-3"
        }),
    );
    assert_eq!(stale_ctx.status, 409);

    // Start valid probe, replay same nonce (must not start 2nd cycle), then revoke mid-cycle!
    let valid_payload = serde_json::json!({
        "target_surface": "stock_top",
        "observed_surface": "stock_top",
        "plate_confirmed": true,
        "clip_confirmed": true,
        "expected_context_hash": state0.probe_context_hash,
        "request_nonce": "p-interrupt-1"
    });
    let started = authed_post(&ctrl, "/api/probe-z", &cookie, &csrf, &valid_payload);
    assert_eq!(started.status, 200);
    let replayed = authed_post(&ctrl, "/api/probe-z", &cookie, &csrf, &valid_payload);
    assert_eq!(replayed.status, 200);
    assert_eq!(
        replayed.json::<Value>().expect("json")["deduplicated"],
        Value::Bool(true)
    );
    assert_eq!(target.lock().expect("lock").probe_starts, 1);

    thread::sleep(Duration::from_millis(50));
    let signaled = ctrl.stop_session().expect("owned probe");
    target.lock().unwrap().remote_stop_motion(signaled);
    thread::sleep(Duration::from_millis(280));
    assert!(
        !target.lock().expect("lock").z_trusted,
        "interrupted mobile probe must NEVER publish Z0"
    );

    // Re-login and complete a full uninterrupted probe cycle -> Z0 published.
    let (_, new_password) = ctrl
        .start_session_in_memory_for_test(60, "fr", "mm")
        .unwrap();
    assert_ne!(password, new_password);
    let (cookie2, csrf2) = login_in_memory(&ctrl, &new_password, "Phone Probe 2");
    let full_probe = authed_post(
        &ctrl,
        "/api/probe-z",
        &cookie2,
        &csrf2,
        &serde_json::json!({
            "target_surface": "stock_top",
            "observed_surface": "stock_top",
            "plate_confirmed": true,
            "clip_confirmed": true,
            "expected_context_hash": state0.probe_context_hash,
            "request_nonce": "p-complete-1"
        }),
    );
    assert_eq!(full_probe.status, 200);
    thread::sleep(Duration::from_millis(320));
    let state_after = authed_get_state(&ctrl, &cookie2);
    assert!(
        state_after.z_reference_trusted,
        "completed probe must publish Z0"
    );
    assert_eq!(
        state_after.z_reference_surface,
        Some(ZReferenceSurface::StockTop)
    );
}

#[test]
fn active_job_pause_and_fast_path_live_stop() {
    let (_dir, target, mut ctrl) = setup_fake_controller("job-pause-stop");

    // Attach an observable LiveStopHandle to verify fast-path trigger_stop().
    let stop_flag = Arc::new(AtomicBool::new(false));
    let retract_stop_flag = Arc::new(AtomicBool::new(false));
    let arb = Arc::new(Mutex::new(WorkerArbitration::default()));
    let lease = Arc::new(Mutex::new(JogLeaseState::default()));
    let job_op = arb.lock().expect("arb").try_admit(true).expect("admit job");
    {
        let guard = target.lock().expect("lock");
        *guard.live_stop_registry.lock().expect("reg lock") = Some(LiveStopHandle::from_parts(
            Arc::clone(&stop_flag),
            Arc::clone(&retract_stop_flag),
            Arc::clone(&arb),
            Arc::clone(&lease),
        ));
    }
    target.lock().expect("lock").lifecycle = ExecutionLifecycle::Running;

    let (_st, password) = ctrl
        .start_session_in_memory_for_test(60, "fr", "mm")
        .expect("start session");
    let (cookie, csrf) = login_in_memory(&ctrl, &password, "Phone Job");

    // Jog and probe are blocked while job is running.
    let jog_during_job = authed_post(
        &ctrl,
        "/api/jog/step",
        &cookie,
        &csrf,
        &serde_json::json!({ "axis": "X", "step_mm": 1.0, "request_nonce": "j-blocked" }),
    );
    assert_eq!(jog_during_job.status, 409);

    // Pause succeeds without extra confirmation.
    let pause_resp = authed_post(
        &ctrl,
        "/api/job/pause",
        &cookie,
        &csrf,
        &serde_json::json!({}),
    );
    assert_eq!(pause_resp.status, 200);
    assert_eq!(
        target.lock().expect("lock").lifecycle,
        ExecutionLifecycle::PauseRequested
    );

    // Stop triggers BOTH fast-path LiveStopHandle and remote_request_stop().
    let stop_resp = authed_post(
        &ctrl,
        "/api/job/stop",
        &cookie,
        &csrf,
        &serde_json::json!({}),
    );
    assert_eq!(stop_resp.status, 200);
    assert!(
        stop_flag.load(Ordering::Acquire),
        "LiveStopHandle fast-path must be triggered by /api/job/stop"
    );
    assert!(
        !retract_stop_flag.load(Ordering::Acquire),
        "one click must signal the worker once"
    );
    assert_eq!(target.lock().expect("lock").stop_job_calls, 1);
    let handle = target
        .lock()
        .unwrap()
        .live_stop_registry
        .lock()
        .unwrap()
        .clone()
        .unwrap();
    assert!(handle.covers_active_operation());
    arb.lock().unwrap().finish(job_op);
    let next = arb.lock().unwrap().try_admit(false).unwrap();
    assert!(!handle.covers_active_operation());
    arb.lock().unwrap().finish(next);
    assert_eq!(
        target.lock().expect("lock").lifecycle,
        ExecutionLifecycle::Aborted
    );
}

#[test]
#[allow(deprecated)]
fn local_ca_persists_with_private_permissions() {
    let tls_dir = TempTlsDir::new("daemon-tls");

    // Verify durable CA creation, Unix 0700/0600 permissions, and byte-identical persistence across restarts.
    let (ca_pem_1, ca_fp_1) = {
        let ctrl1 = RemoteWebController::new(tls_dir.path.clone());
        ctrl1.export_ca_certificate().expect("export CA 1")
    };
    assert!(ca_pem_1.contains("BEGIN CERTIFICATE"));
    assert_eq!(ca_fp_1.len(), 64);

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let dir_mode = fs::metadata(&tls_dir.path)
            .expect("tls_dir meta")
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(dir_mode, 0o700, "tls_dir must have 0700 permissions");
        let key_mode = fs::metadata(tls_dir.path.join("workshop-root-ca.key.pem"))
            .expect("ca key meta")
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(key_mode, 0o600, "CA private key must have 0600 permissions");
    }

    // Bind real MachineDaemon in simulation mode using the same tls_dir.
    let mut daemon_raw = MachineDaemon::new_offline();
    daemon_raw.set_remote_tls_dir(tls_dir.path.clone());
    let daemon = daemon_raw.into_shared();

    let export_resp = daemon
        .lock()
        .expect("daemon lock")
        .handle_request(&DaemonRequestEnvelope {
            protocol_version: IPC_PROTOCOL_VERSION,
            request_id: 1,
            payload: DaemonRequest::RemoteExportCaCert,
        });
    match export_resp {
        Ok(DaemonResponse::RemoteCaCertificate {
            pem,
            fingerprint_sha256,
        }) => {
            assert_eq!(pem, ca_pem_1);
            assert_eq!(fingerprint_sha256, ca_fp_1);
        }
        other => panic!("unexpected response: {other:?}"),
    }
}

#[test]
#[allow(deprecated)]
fn loopback_verified_tls_handshake_and_session_expiry() {
    let tls_dir = TempTlsDir::new("loopback-expiry");
    let mut daemon_raw = MachineDaemon::new_offline();
    daemon_raw.set_remote_tls_dir(tls_dir.path.clone());
    let daemon = daemon_raw.into_shared();
    let (ca_pem_1, ca_fp_1) = RemoteWebController::new(tls_dir.path.clone())
        .export_ca_certificate()
        .unwrap();
    let start_resp = daemon
        .lock()
        .expect("daemon lock")
        .handle_request(&DaemonRequestEnvelope {
            protocol_version: IPC_PROTOCOL_VERSION,
            request_id: 2,
            payload: DaemonRequest::RemoteStartSession {
                ttl_secs: 2,
                locale: "en".to_owned(),
                display_units: "mm".to_owned(),
                bind_loopback_only: true,
                bind_address: None,
            },
        });

    let (port, password) = match start_resp {
        Ok(DaemonResponse::RemoteSessionStarted {
            status,
            one_time_password,
            snapshot,
        }) => {
            assert!(status.active);
            let p = snapshot
                .remote_control
                .listen_port
                .expect("listening TCP port");
            assert_eq!(
                snapshot.remote_control.tls_ca_fingerprint_sha256.as_deref(),
                Some(ca_fp_1.as_str())
            );
            (p, one_time_password)
        }
        other => panic!("unexpected start response: {other:?}"),
    };

    // Connect a real rustls ClientConnection trusting ONLY the exported Workshop Root CA!
    let ca_der = decode_pem_for_test(&ca_pem_1);
    let mut roots = rustls::RootCertStore::empty();
    roots.add(ca_der).expect("add Root CA to store");
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let client_cfg = Arc::new(
        rustls::ClientConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .expect("protocol versions")
            .with_root_certificates(roots)
            .with_no_client_auth(),
    );

    let login_json = serde_json::json!({
        "password": password,
        "device_label": "Real TLS Phone"
    })
    .to_string();
    let host_hdr = format!("localhost:{port}");
    let origin_hdr = format!("https://localhost:{port}");
    let login_wire = build_raw_http(
        "POST",
        "/api/auth/login",
        &[("Host", &host_hdr), ("Origin", &origin_hdr)],
        &login_json,
    );
    let (login_status, login_headers, login_body) =
        send_tls_http_request(port, "localhost", &client_cfg, &login_wire);
    assert_eq!(login_status, 200);
    let cookie = login_headers
        .get("set-cookie")
        .expect("set-cookie")
        .split(';')
        .next()
        .expect("cookie pair")
        .to_owned();
    let parsed_login: Value = serde_json::from_slice(&login_body).expect("login body json");
    assert_eq!(parsed_login["locale"], "en");

    // Also verify IP SAN (127.0.0.1) over real TLS!
    let ip_host = format!("127.0.0.1:{port}");
    let state_wire = build_raw_http(
        "GET",
        "/api/state",
        &[("Host", &ip_host), ("Cookie", &cookie)],
        "",
    );
    let (st_code, _, st_body) = send_tls_http_request(port, "127.0.0.1", &client_cfg, &state_wire);
    assert_eq!(st_code, 200);
    let dto: RemoteMobileStateDto = serde_json::from_slice(&st_body).expect("mobile state dto");
    assert_eq!(dto.locale, "en");

    // Wait for 2-second TTL expiration -> watchdog must close TCP listener and invalidate session!
    thread::sleep(Duration::from_millis(2250));
    let snap = daemon.lock().expect("daemon lock").snapshot();
    assert!(
        !snap.remote_control.active,
        "session must deactivate automatically upon TTL expiration"
    );
    let addr: SocketAddr = format!("127.0.0.1:{port}").parse().expect("socket addr");
    assert!(
        TcpStream::connect_timeout(&addr, Duration::from_millis(150)).is_err(),
        "TCP port must stop listening immediately after TTL expiration"
    );
}

#[test]
fn dropping_mobile_session_interrupts_simulated_probe() {
    let tls_dir = TempTlsDir::new("daemon-probe-drop");
    let mut daemon_raw = MachineDaemon::new_offline();
    daemon_raw.set_remote_tls_dir(tls_dir.path.clone());
    let daemon = daemon_raw.into_shared();

    // Test real MachineDaemon interruptible 280 ms Z-probe via in-memory session + revocation mid-cycle.
    let mut standalone_ctrl = RemoteWebController::new(tls_dir.path.clone());
    let weak: std::sync::Weak<Mutex<dyn RemoteDaemonTarget>> = Arc::downgrade(&daemon) as _;
    standalone_ctrl.bind_daemon(weak, daemon.lock().unwrap().live_stop_registry());

    let (_st, pwd) = standalone_ctrl
        .start_session_in_memory_for_test(60, "fr", "mm")
        .expect("start session");
    let (cookie, csrf) = login_in_memory(&standalone_ctrl, &pwd, "Atelier Sim");
    let state0 = authed_get_state(&standalone_ctrl, &cookie);

    // Launch probe on real MachineDaemon simulation, then drop controller after 60 ms (< 280 ms)!
    let probe_res = authed_post(
        &standalone_ctrl,
        "/api/probe-z",
        &cookie,
        &csrf,
        &serde_json::json!({
            "target_surface": state0.target_z_surface,
            "observed_surface": state0.target_z_surface,
            "plate_confirmed": true,
            "clip_confirmed": true,
            "expected_context_hash": state0.probe_context_hash,
            "request_nonce": "sim-probe-drop"
        }),
    );
    assert_eq!(probe_res.status, 200, "{}", probe_res.body_text());
    thread::sleep(Duration::from_millis(60));
    drop(standalone_ctrl);
    thread::sleep(Duration::from_millis(300));
    let snap = daemon.lock().expect("daemon lock").snapshot();
    assert_ne!(
        snap.machine_state.z_reference_trust,
        fabsbp_core::TrustLevel::Trusted,
        "dropping controller mid-probe must interrupt MachineDaemon Z-probe before Z0 publication"
    );
}

#[test]
fn loopback_stop_session_closes_listener() {
    let tls_dir = TempTlsDir::new("loopback-close");
    let mut daemon_raw = MachineDaemon::new_offline();
    daemon_raw.set_remote_tls_dir(tls_dir.path.clone());
    let daemon = daemon_raw.into_shared();
    // Also verify explicit RemoteStopSession closes TCP port immediately.
    let start_resp = daemon
        .lock()
        .expect("daemon lock")
        .handle_request(&DaemonRequestEnvelope {
            protocol_version: IPC_PROTOCOL_VERSION,
            request_id: 10,
            payload: DaemonRequest::RemoteStartSession {
                ttl_secs: 120,
                locale: "fr".to_owned(),
                display_units: "mm".to_owned(),
                bind_loopback_only: true,
                bind_address: None,
            },
        });
    let port = match start_resp {
        Ok(DaemonResponse::RemoteSessionStarted { snapshot, .. }) => {
            snapshot.remote_control.listen_port.expect("port")
        }
        other => panic!("unexpected start: {other:?}"),
    };

    let stop_resp = daemon
        .lock()
        .expect("daemon lock")
        .handle_request(&DaemonRequestEnvelope {
            protocol_version: IPC_PROTOCOL_VERSION,
            request_id: 11,
            payload: DaemonRequest::RemoteStopSession,
        })
        .expect("stop session");
    match stop_resp {
        DaemonResponse::Snapshot(snap) => assert!(!snap.remote_control.active),
        other => panic!("expected Snapshot, got {other:?}"),
    }
    let addr: SocketAddr = format!("127.0.0.1:{port}").parse().expect("addr");
    assert!(
        TcpStream::connect_timeout(&addr, Duration::from_millis(150)).is_err(),
        "RemoteStopSession must immediately close the listening TCP port"
    );
}

fn send_tls_http_request(
    port: u16,
    sni_host: &str,
    client_cfg: &Arc<rustls::ClientConfig>,
    raw_http: &[u8],
) -> (u16, HashMap<String, String>, Vec<u8>) {
    let addr: SocketAddr = format!("127.0.0.1:{port}").parse().expect("addr");
    let tcp = TcpStream::connect_timeout(&addr, Duration::from_secs(2)).expect("connect TLS port");
    tcp.set_read_timeout(Some(Duration::from_secs(3)))
        .expect("read timeout");
    tcp.set_write_timeout(Some(Duration::from_secs(3)))
        .expect("write timeout");
    let server_name = ServerName::try_from(sni_host.to_owned()).expect("server name");
    let conn = rustls::ClientConnection::new(Arc::clone(client_cfg), server_name)
        .expect("client connection");
    let mut tls = rustls::StreamOwned::new(conn, tcp);
    tls.write_all(raw_http).expect("write TLS request");
    tls.flush().expect("flush TLS request");

    let mut raw_resp = Vec::new();
    let _ = tls.read_to_end(&mut raw_resp);
    let split = raw_resp
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .expect("HTTP header separator");
    let hdr_text = std::str::from_utf8(&raw_resp[..split]).expect("utf8 headers");
    let mut lines = hdr_text.split("\r\n");
    let status_line = lines.next().expect("status line");
    let status_code = status_line
        .split_whitespace()
        .nth(1)
        .expect("status code token")
        .parse::<u16>()
        .expect("u16 status");
    let mut headers = HashMap::new();
    for line in lines {
        if let Some((k, v)) = line.split_once(':') {
            headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_owned());
        }
    }
    (status_code, headers, raw_resp[split + 4..].to_vec())
}

fn decode_pem_for_test(pem: &str) -> CertificateDer<'static> {
    let begin = "-----BEGIN CERTIFICATE-----";
    let end = "-----END CERTIFICATE-----";
    let s = pem.find(begin).expect("PEM begin") + begin.len();
    let body = &pem[s..s + pem[s..].find(end).expect("PEM end")];
    let mut out = Vec::new();
    let mut quad = [0_u8; 4];
    let mut qlen = 0;
    let mut pad = 0;
    for b in body.bytes().filter(|b| !b.is_ascii_whitespace()) {
        let v = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => {
                pad += 1;
                0
            }
            _ => panic!("invalid base64 byte"),
        };
        quad[qlen] = v;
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
    CertificateDer::from(out)
}

#[test]
fn audit_regressions_nonzero_work_origin_coords_hold_stop_race_and_probe_wifi_loss() {
    // 1. P0 Regression: Non-zero XY work origin MUST never be subtracted twice on mobile!
    let tls_dir = TempTlsDir::new("audit-coords");
    let mut daemon = MachineDaemon::new_offline();
    daemon.set_remote_tls_dir(tls_dir.path.clone());
    // Home XY, jog to machine (170, 200, 40), set work origin at (120, 80) -> work XY MUST be (50, 120)!
    let _ = daemon.handle_request(&DaemonRequestEnvelope {
        protocol_version: IPC_PROTOCOL_VERSION,
        request_id: 1,
        payload: DaemonRequest::SimHomeXy,
    });
    let _ = daemon.handle_request(&DaemonRequestEnvelope {
        protocol_version: IPC_PROTOCOL_VERSION,
        request_id: 2,
        payload: DaemonRequest::SimManualJog {
            dx_mm: 170.0,
            dy_mm: 200.0,
            dz_mm: 40.0,
            speed_mm_s: None,
        },
    });
    let _ = daemon.handle_request(&DaemonRequestEnvelope {
        protocol_version: IPC_PROTOCOL_VERSION,
        request_id: 3,
        payload: DaemonRequest::SimSetWorkOrigin {
            x_mm: 120.0,
            y_mm: 80.0,
        },
    });
    let mob_state = daemon.remote_mobile_state("fr", "mm", RemoteActiveController::Desktop);
    // V2xx step resolution is 4000 steps/in (~0.00635 mm/step).
    assert!((mob_state.machine_pos_mm.x - 170.0).abs() < 0.01);
    assert!((mob_state.machine_pos_mm.y - 200.0).abs() < 0.01);
    assert!((mob_state.machine_pos_mm.z - 40.0).abs() < 0.01);
    assert!(
        (mob_state.work_pos_mm.x - 50.0).abs() < 0.01
            && (mob_state.work_pos_mm.y - 120.0).abs() < 0.01,
        "work_pos_mm MUST equal machine_pos - work_origin (got {:?})",
        mob_state.work_pos_mm
    );

    // 2. P1 Regression: `hold/stop` arriving BEFORE `hold/start` (< 1 RTT reorder/race) MUST cancel that gesture_id!
    let (_dir, target, mut ctrl) = setup_fake_controller("audit-hold-race");
    let (_st, password) = ctrl
        .start_session_in_memory_for_test(60, "fr", "mm")
        .expect("start in-memory session");
    let (cookie, csrf) = login_in_memory(&ctrl, &password, "Phone Race");

    let stop_first = authed_post(
        &ctrl,
        "/api/jog/hold/stop",
        &cookie,
        &csrf,
        &serde_json::json!({ "gesture_id": "g-reordered-1" }),
    );
    assert_eq!(stop_first.status, 200);

    let late_start = authed_post(
        &ctrl,
        "/api/jog/hold/start",
        &cookie,
        &csrf,
        &serde_json::json!({ "axis": "X", "dir": 1, "gesture_id": "g-reordered-1" }),
    );
    assert_eq!(
        late_start.status, 409,
        "a gesture_id whose stop arrived before start MUST never start a 450 ms lease"
    );
    assert_eq!(target.lock().expect("lock").hold_starts, 0);

    // 3. P1 Regression: Wi-Fi loss during an in-flight mobile Z-probe (no heartbeat within TTL)
    //    MUST automatically abort the probe in the watchdog without publishing Z0!
    ctrl.set_probe_heartbeat_ttl_for_test(Duration::from_millis(80));
    let st0 = authed_get_state(&ctrl, &cookie);
    let probe_res = authed_post(
        &ctrl,
        "/api/probe-z",
        &cookie,
        &csrf,
        &serde_json::json!({
            "target_surface": "spoilboard",
            "observed_surface": "spoilboard",
            "plate_confirmed": true,
            "clip_confirmed": true,
            "expected_context_hash": st0.probe_context_hash,
            "request_nonce": "p-wifi-drop-1"
        }),
    );
    assert_eq!(probe_res.status, 200);
    // Simulate total Wi-Fi silence past the 80 ms probe heartbeat TTL and past the 250 ms fake probe timer.
    std::thread::sleep(Duration::from_millis(320));
    assert!(
        !target.lock().expect("lock").z_trusted,
        "mobile Wi-Fi silence during Z-probe MUST interrupt the probe and NEVER publish Z0!"
    );

    // 4. P2 Regression: Dynamic desktop locale & display_units sync to running mobile session.
    ctrl.update_preferences("en", "in");
    let st_updated = authed_get_state(&ctrl, &cookie);
    assert_eq!(st_updated.locale, "en");
    assert_eq!(st_updated.display_units, "in");
}

#[test]
fn observing_session_expiry_and_close_leave_desktop_job_running() {
    let (_dir, target, mut ctrl) = setup_fake_controller("observer");
    target.lock().unwrap().lifecycle = ExecutionLifecycle::Running;
    ctrl.start_session_in_memory_for_test(60, "fr", "mm")
        .unwrap();
    assert_eq!(ctrl.stop_session(), None);
    let (_, password) = ctrl
        .start_session_in_memory_for_test(1, "fr", "mm")
        .unwrap();
    let (cookie, _) = login_in_memory(&ctrl, &password, "Observer");
    assert_eq!(
        authed_get_state(&ctrl, &cookie).lifecycle,
        ExecutionLifecycle::Running
    );
    thread::sleep(Duration::from_millis(1150));
    assert!(!ctrl.status().active);
    drop(ctrl);
    let machine = target.lock().unwrap();
    assert_eq!((machine.stop_motion_calls, machine.stop_job_calls), (0, 0));
    assert_eq!(machine.lifecycle, ExecutionLifecycle::Running);
}

#[test]
fn stale_observations_and_superseded_gestures_cannot_admit_motion() {
    let (_dir, target, mut ctrl) = setup_fake_controller("admission");
    let (_, password) = ctrl
        .start_session_in_memory_for_test(60, "fr", "mm")
        .unwrap();
    let (cookie, csrf) = login_in_memory(&ctrl, &password, "Phone");
    let epoch = authed_get_state(&ctrl, &cookie).control_epoch.to_string();
    let headers = [
        ("Origin", "https://127.0.0.1:8443"),
        ("Cookie", cookie.as_str()),
        ("X-FabSBP-CSRF", csrf.as_str()),
        ("X-FabSBP-Control-Epoch", epoch.as_str()),
    ];
    let step = serde_json::json!({"axis":"X","step_mm":1,"request_nonce":"old-step"});
    let hold = serde_json::json!({"axis":"Z","dir":1,"gesture_id":"old-hold"});
    for age in [None, Some(1501)] {
        target.lock().unwrap().observation_age = age;
        for (path, body) in [
            ("/api/jog/step", &step),
            ("/api/jog/hold/start", &hold),
            ("/api/probe-z", &step),
        ] {
            let response = ctrl.handle_http_request_for_test(&build_raw_http(
                "POST",
                path,
                &headers,
                &body.to_string(),
            ));
            assert_eq!(response.status, 409);
            assert!(response.body_text().contains("télémétrie"));
        }
    }
    assert_eq!(
        authed_post(
            &ctrl,
            "/api/job/stop",
            &cookie,
            &csrf,
            &serde_json::json!({})
        )
        .status,
        200
    );
    target.lock().unwrap().observation_age = Some(0);
    assert_eq!(
        ctrl.handle_http_request_for_test(&build_raw_http(
            "POST",
            "/api/jog/step",
            &headers,
            &step.to_string()
        ))
        .status,
        409
    );
    assert_eq!(ctrl.on_desktop_takeover(), None);
    assert_eq!(
        ctrl.handle_http_request_for_test(&build_raw_http(
            "POST",
            "/api/jog/hold/start",
            &headers,
            &hold.to_string()
        ))
        .status,
        409
    );
    assert_eq!(target.lock().unwrap().step_calls, 0);
    assert_eq!(target.lock().unwrap().hold_starts, 0);
    assert_eq!(
        authed_post(&ctrl, "/api/jog/step", &cookie, &csrf, &step).status,
        200
    );
}

#[test]
fn watchdog_and_close_finish_while_desktop_owns_daemon_mutex() {
    let (_dir, target, mut ctrl) = setup_fake_controller("close-while-busy");
    let (_, password) = ctrl
        .start_session_in_memory_for_test(60, "fr", "mm")
        .unwrap();
    let (cookie, csrf) = login_in_memory(&ctrl, &password, "Phone");
    let hold = serde_json::json!({"axis":"Y","dir":1,"gesture_id":"held"});
    assert_eq!(
        authed_post(&ctrl, "/api/jog/hold/start", &cookie, &csrf, &hold).status,
        200
    );
    let mut machine = target.lock().unwrap();
    let deadline = Instant::now() + Duration::from_secs(2);
    while ctrl.status().active_controller == RemoteActiveController::Mobile {
        assert!(
            Instant::now() < deadline,
            "watchdog failed to invalidate expired lease"
        );
        thread::sleep(Duration::from_millis(10));
    }
    let (tx, rx) = std::sync::mpsc::channel();
    let closer = thread::spawn(move || {
        let _ = tx.send(ctrl.stop_session());
    });
    let pending = rx
        .recv_timeout(Duration::from_secs(1))
        .expect("close waited on its own daemon lock");
    machine.remote_stop_motion(pending.expect("expired gesture still needs a simulated stop"));
    assert!(machine.active_hold.is_none());
    drop(machine);
    closer.join().unwrap();
}
