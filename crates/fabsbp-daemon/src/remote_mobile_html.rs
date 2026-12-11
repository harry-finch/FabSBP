//! Autonomous offline HTML5/CSS/JS mobile remote-control shell (`R-031`).
//!
//! Security boundary:
//! - Served identically before and after login (`GET /`); contains ZERO machine state,
//!   ZERO host paths, ZERO session tokens, and ZERO external network URLs.
//! - All telemetry is fetched from `/api/state` only after explicit password authentication.

/// Static self-contained HTML5 application served at `GET /`.
pub(crate) const MOBILE_SHELL_HTML: &str = r#"<!DOCTYPE html>
<html lang="fr">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1, maximum-scale=1, user-scalable=no">
<title>FabSBP — Télécommande Atelier</title>
<style>
:root {
  --bg-0: #0f1115;
  --bg-1: #171a21;
  --bg-2: #202530;
  --bg-3: #2a303d;
  --fg-0: #f3f5f8;
  --fg-1: #c2c8d4;
  --fg-2: #8b93a5;
  --border: #313847;
  --accent: #3b82f6;
  --ok: #10b981;
  --warn: #f59e0b;
  --danger: #dc2626;
  --danger-hi: #ef4444;
  --mono: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
  --sans: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif;
}
* { box-sizing: border-box; }
html, body {
  margin: 0;
  padding: 0;
  background: var(--bg-0);
  color: var(--fg-0);
  font-family: var(--sans);
  font-size: 15px;
  line-height: 1.35;
  -webkit-tap-highlight-color: transparent;
}
body {
  max-width: 680px;
  margin: 0 auto;
  padding: 10px 10px 88px;
}
.card {
  background: var(--bg-1);
  border: 1px solid var(--border);
  border-radius: 10px;
  padding: 12px;
  margin-bottom: 10px;
}
.row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  flex-wrap: wrap;
}
.badge {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  padding: 3px 8px;
  border-radius: 6px;
  font-size: 12px;
  font-weight: 700;
  letter-spacing: 0.03em;
  text-transform: uppercase;
  background: var(--bg-2);
  border: 1px solid var(--border);
}
.badge.sim { color: #fbbf24; border-color: #92400e; background: rgba(245, 158, 11, 0.14); }
.badge.live { color: #f87171; border-color: #991b1b; background: rgba(220, 38, 38, 0.18); }
.badge.ok { color: #34d399; border-color: #065f46; background: rgba(16, 185, 129, 0.14); }
.badge.warn { color: #fbbf24; border-color: #92400e; background: rgba(245, 158, 11, 0.14); }
.badge.err { color: #fca5a5; border-color: #b91c1c; background: rgba(220, 38, 38, 0.24); }
.banner {
  border-radius: 8px;
  padding: 10px 12px;
  margin-bottom: 10px;
  font-weight: 600;
  font-size: 13.5px;
  border: 1px solid;
}
.banner.err { background: rgba(220, 38, 38, 0.2); border-color: #dc2626; color: #fecaca; }
.banner.warn { background: rgba(245, 158, 11, 0.18); border-color: #d97706; color: #fde68a; }
.hidden { display: none !important; }
h1 { font-size: 17px; margin: 0; font-weight: 700; }
h2 { font-size: 13px; margin: 0 0 8px; color: var(--fg-1); text-transform: uppercase; letter-spacing: 0.05em; }
.dro-grid {
  display: grid;
  grid-template-columns: repeat(3, 1fr);
  gap: 8px;
}
.dro-axis {
  background: var(--bg-0);
  border: 1px solid var(--border);
  border-radius: 8px;
  padding: 8px;
}
.dro-label {
  font-size: 12px;
  font-weight: 700;
  color: var(--fg-2);
  display: flex;
  justify-content: space-between;
}
.dro-val {
  font-family: var(--mono);
  font-variant-numeric: tabular-nums;
  font-size: 19px;
  font-weight: 700;
  margin-top: 3px;
}
.dro-sub {
  font-family: var(--mono);
  font-variant-numeric: tabular-nums;
  font-size: 11.5px;
  color: var(--fg-2);
  margin-top: 2px;
}
.btn {
  appearance: none;
  border: 1px solid var(--border);
  background: var(--bg-2);
  color: var(--fg-0);
  border-radius: 8px;
  min-height: 48px;
  padding: 10px 14px;
  font-size: 15px;
  font-weight: 700;
  cursor: pointer;
  user-select: none;
  -webkit-user-select: none;
}
.btn:disabled {
  opacity: 0.42;
  cursor: not-allowed;
}
.btn.primary { background: var(--accent); border-color: #2563eb; color: #fff; }
.btn.warn { background: #b45309; border-color: #d97706; color: #fff; }
.btn.stop {
  background: var(--danger);
  border-color: #f87171;
  color: #fff;
  font-size: 17px;
  letter-spacing: 0.04em;
}
.seg {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 6px;
  margin-bottom: 10px;
}
.seg .btn.active {
  background: var(--accent);
  border-color: #60a5fa;
  color: #fff;
}
.steps-row {
  display: grid;
  grid-template-columns: repeat(4, 1fr);
  gap: 6px;
  margin-bottom: 10px;
}
.steps-row .btn { min-height: 40px; font-size: 13px; font-family: var(--mono); padding: 6px; }
.steps-row .btn.active { border-color: #60a5fa; background: var(--bg-3); }
.jog-grid {
  display: grid;
  grid-template-columns: repeat(3, 1fr);
  gap: 8px;
}
.jog-pad {
  touch-action: none;
  user-select: none;
  -webkit-user-select: none;
  min-height: 58px;
  font-family: var(--mono);
  font-size: 17px;
}
.jog-pad.holding {
  background: #1d4ed8;
  border-color: #93c5fd;
}
input[type="password"], input[type="text"] {
  width: 100%;
  min-height: 48px;
  padding: 10px 12px;
  border-radius: 8px;
  border: 1px solid var(--border);
  background: var(--bg-0);
  color: var(--fg-0);
  font-family: var(--mono);
  font-size: 17px;
}
.field { margin-bottom: 10px; }
.field label { display: block; font-size: 13px; color: var(--fg-1); margin-bottom: 5px; }
.check-row {
  display: flex;
  align-items: flex-start;
  gap: 10px;
  padding: 9px;
  border: 1px solid var(--border);
  border-radius: 8px;
  background: var(--bg-0);
  margin-bottom: 8px;
}
.check-row input { width: 22px; height: 22px; margin-top: 1px; flex-shrink: 0; }
.sticky-footer {
  position: fixed;
  left: 0;
  right: 0;
  bottom: 0;
  z-index: 80;
  background: rgba(15, 17, 21, 0.96);
  border-top: 1px solid var(--border);
  padding: 8px 10px;
}
.sticky-inner {
  max-width: 680px;
  margin: 0 auto;
  display: grid;
  grid-template-columns: 1fr 1.35fr;
  gap: 8px;
}
.modal-backdrop {
  position: fixed;
  inset: 0 0 64px 0;
  background: rgba(0, 0, 0, 0.78);
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 14px;
  z-index: 50;
}
.modal {
  background: var(--bg-1);
  border: 1px solid var(--border);
  border-radius: 12px;
  padding: 14px;
  width: 100%;
  max-width: 480px;
}
.note { font-size: 12px; color: var(--fg-2); margin-top: 6px; }
</style>
</head>
<body>

<div id="login-view" class="card">
  <div class="row" style="margin-bottom:10px">
    <h1 id="t-login-title">FabSBP — Télécommande Atelier</h1>
    <span class="badge">HTTPS LOCAL</span>
  </div>
  <p id="t-login-desc" class="note" style="margin-bottom:12px">
    Saisissez le mot de passe temporaire affiché sur le poste principal. L’arrêt d’urgence physique demeure le bouton matériel de la machine.
  </p>
  <div id="login-error" class="banner err hidden" role="alert"></div>
  <form id="login-form" autocomplete="off">
    <div class="field">
      <label for="pwd-input" id="t-pwd-label">Mot de passe de session</label>
      <input id="pwd-input" type="password" inputmode="text" autocapitalize="characters" autocomplete="off" spellcheck="false" required>
    </div>
    <div class="field">
      <label for="label-input" id="t-dev-label">Nom de l’appareil (optionnel)</label>
      <input id="label-input" type="text" maxlength="48" placeholder="Mobile atelier">
    </div>
    <button type="submit" id="login-btn" class="btn primary" style="width:100%">Ouvrir la télécommande</button>
  </form>
</div>

<div id="cockpit-view" class="hidden">
  <div class="card">
    <div class="row">
      <div style="display:flex;gap:6px;flex-wrap:wrap;align-items:center">
        <span id="mode-badge" class="badge sim">SIMULATION</span>
        <span id="conn-badge" class="badge ok">CONNECTÉ</span>
        <span id="ctrl-badge" class="badge">MAIN : POSTE</span>
      </div>
      <button type="button" id="logout-btn" class="btn" style="min-height:36px;padding:6px 10px;font-size:12.5px">Déconnexion</button>
    </div>
    <div class="note" id="job-line" style="margin-top:8px"></div>
  </div>

  <div id="stale-banner" class="banner err hidden" role="alert"></div>
  <div id="alarm-banner" class="banner err hidden" role="alert"></div>
  <div id="uncertain-banner" class="banner warn hidden" role="alert">
    <div id="uncertain-text"></div>
    <button type="button" id="ack-uncertain-btn" class="btn" style="min-height:34px;margin-top:6px;font-size:12px">Compris</button>
  </div>
  <div id="cmd-error-banner" class="banner err hidden" role="alert"></div>

  <div class="card">
    <div class="row" style="margin-bottom:8px">
      <h2 id="t-pos-title" style="margin:0">Coordonnées (Travail / Machine)</h2>
      <span id="units-badge" class="badge">mm</span>
    </div>
    <div class="dro-grid">
      <div class="dro-axis">
        <div class="dro-label"><span>X</span><span id="xy-trust-dot"></span></div>
        <div class="dro-val" id="wcs-x">0.00</div>
        <div class="dro-sub" id="mcs-x">M 0.00</div>
      </div>
      <div class="dro-axis">
        <div class="dro-label"><span>Y</span><span id="homed-dot"></span></div>
        <div class="dro-val" id="wcs-y">0.00</div>
        <div class="dro-sub" id="mcs-y">M 0.00</div>
      </div>
      <div class="dro-axis">
        <div class="dro-label"><span>Z</span><span id="z-trust-dot"></span></div>
        <div class="dro-val" id="wcs-z">0.00</div>
        <div class="dro-sub" id="mcs-z">M 0.00</div>
      </div>
    </div>
    <div class="row" style="margin-top:8px">
      <span id="trust-xy-badge" class="badge warn">XY non référencé</span>
      <span id="trust-z-badge" class="badge warn">Z0 non établi</span>
      <span id="lifecycle-badge" class="badge">IDLE</span>
    </div>
  </div>

  <div id="prep-card" class="card">
    <h2 id="t-jog-title">Déplacement (Jog préparation)</h2>
    <div class="seg">
      <button type="button" id="mode-step-btn" class="btn active">Mode Pas</button>
      <button type="button" id="mode-hold-btn" class="btn">Mode Continu</button>
    </div>
    <div id="step-selector" class="steps-row"></div>
    <div class="jog-grid">
      <button type="button" class="btn jog-pad" data-axis="Y" data-dir="1">Y+</button>
      <button type="button" class="btn jog-pad" data-axis="Z" data-dir="1">Z+</button>
      <button type="button" class="btn" id="open-probe-btn">Palpage Z</button>
      <button type="button" class="btn jog-pad" data-axis="X" data-dir="-1">X-</button>
      <button type="button" class="btn jog-pad" data-axis="Y" data-dir="-1">Y-</button>
      <button type="button" class="btn jog-pad" data-axis="X" data-dir="1">X+</button>
      <div></div>
      <button type="button" class="btn jog-pad" data-axis="Z" data-dir="-1">Z-</button>
      <div></div>
    </div>
    <div id="jog-hint" class="note"></div>
  </div>

  <div class="note" id="estop-note">
    Arrêt logiciel FabSBP uniquement. Gardez la machine en vue et l’arrêt d’urgence matériel à portée.
  </div>
</div>

<div id="sticky-bar" class="sticky-footer hidden">
  <div class="sticky-inner">
    <button type="button" id="pause-btn" class="btn warn">PAUSE</button>
    <button type="button" id="stop-btn" class="btn stop">STOP</button>
  </div>
</div>

<div id="probe-modal" class="modal-backdrop hidden" role="dialog" aria-modal="true">
  <div class="modal">
    <h2 id="t-probe-title" style="font-size:15px;color:var(--fg-0)">Confirmation Palpage Z (R-041)</h2>
    <div id="probe-summary" class="note" style="margin-bottom:10px;color:var(--fg-1)"></div>
    <div class="field" style="margin-bottom:8px">
      <label id="t-target-label">Surface Z0 visée :</label>
      <div class="seg" style="margin-bottom:0">
        <button type="button" id="tgt-stock-btn" class="btn">Dessus du brut</button>
        <button type="button" id="tgt-spoil-btn" class="btn">Martyr</button>
      </div>
    </div>
    <div id="probe-mismatch" class="banner warn hidden"></div>
    <label class="check-row">
      <input type="checkbox" id="chk-plate">
      <span id="t-chk-plate">Cale de palpage Z posée à plat sous la fraise</span>
    </label>
    <label class="check-row">
      <input type="checkbox" id="chk-clip">
      <span id="t-chk-clip">Pince crocodile fixée sur la fraise / broche (contact franc)</span>
    </label>
    <div class="field" style="margin-top:8px">
      <label id="t-obs-label">Surface observée sous la cale :</label>
      <div class="seg" style="margin-bottom:0">
        <button type="button" id="obs-stock-btn" class="btn">Dessus du brut</button>
        <button type="button" id="obs-spoil-btn" class="btn">Martyr</button>
      </div>
    </div>
    <div class="row" style="margin-top:12px">
      <button type="button" id="cancel-probe-btn" class="btn" style="flex:1">Annuler</button>
      <button type="button" id="confirm-probe-btn" class="btn primary" style="flex:1.3">Lancer palpage Z</button>
    </div>
  </div>
</div>

<script>
(function () {
  "use strict";

  const STALE_LIMIT_MS = 1500;
  const POLL_MS = 250;
  const HOLD_RENEW_MS = 120;
  const STEPS_MM = [0.1, 1.0, 5.0, 10.0];
  const STEPS_IN = [0.005, 0.05, 0.25, 0.5];

  const I18N = {
    fr: {
      title: "FabSBP — Télécommande Atelier",
      logout: "Déconnexion",
      sim: "SIMULATION",
      live: "MACHINE LIVE",
      connected: "CONNECTÉ",
      disconnected: "HORS LIGNE",
      ctrlDesktop: "MAIN : POSTE",
      ctrlMobile: "MAIN : MOBILE",
      posTitle: "Coordonnées (Travail / Machine)",
      xyOk: "Origine XY fiable",
      xyWarn: "XY non référencé",
      zOk: "Z0 établi",
      zWarn: "Z0 non établi",
      jogTitle: "Déplacement (Jog préparation)",
      modeStep: "Mode Pas",
      modeHold: "Mode Continu",
      probeBtn: "Palpage Z",
      stepHint: "Appui court : un seul incrément borné.",
      holdHint: "Maintenir une seule direction ; relâcher arrête immédiatement (bail 450 ms).",
      jobLockHint: "Programme actif/en pause : repositionnement et reprise réservés au poste principal.",
      staleMsg: "Télémétrie périmée (> 1,5 s) — tous les mouvements sont verrouillés.",
      uncertainMsg: "Réception incertaine — aucun renvoi automatique. Vérifiez l’état machine avant toute nouvelle action.",
      ackBtn: "Compris",
      pause: "PAUSE",
      pauseReq: "PAUSE DEMANDÉE…",
      stop: "STOP",
      stopReq: "ARRÊT DEMANDÉ…",
      estopNote: "Arrêt logiciel FabSBP uniquement. Gardez la machine en vue et l’arrêt d’urgence matériel à portée.",
      probeTitle: "Confirmation Palpage Z (R-041)",
      chkPlate: "Cale de palpage Z posée à plat sous la fraise",
      chkClip: "Pince crocodile fixée sur la fraise / broche",
      targetLabel: "Surface Z0 visée :",
      obsLabel: "Surface réellement observée sous la cale :",
      stock: "Dessus du brut",
      spoil: "Martyr",
      cancel: "Annuler",
      confirmProbe: "Lancer palpage Z",
      targetSummary: "Surface visée : {target} · Attendue programme : {expected}",
      mismatchWarn: "Attention : discordance entre la surface visée et celle exigée par le programme chargé.",
      noJob: "Aucun programme chargé",
      jobPrefix: "Programme : "
    },
    en: {
      title: "FabSBP — Workshop Pendant",
      logout: "Log out",
      sim: "SIMULATION",
      live: "LIVE MACHINE",
      connected: "CONNECTED",
      disconnected: "OFFLINE",
      ctrlDesktop: "CONTROL: DESKTOP",
      ctrlMobile: "CONTROL: MOBILE",
      posTitle: "Coordinates (Work / Machine)",
      xyOk: "XY origin trusted",
      xyWarn: "XY unreferenced",
      zOk: "Z0 established",
      zWarn: "Z0 unreferenced",
      jogTitle: "Jog (Setup Motion)",
      modeStep: "Step Mode",
      modeHold: "Hold Mode",
      probeBtn: "Probe Z",
      stepHint: "Single tap: one bounded increment.",
      holdHint: "Press and hold one direction; releasing stops immediately (450 ms lease).",
      jobLockHint: "Job active/paused: repositioning and resume must be performed on the desktop.",
      staleMsg: "Stale telemetry (> 1.5 s) — all motion commands are locked.",
      uncertainMsg: "Uncertain reception — no automatic retry. Verify machine state before acting again.",
      ackBtn: "Acknowledge",
      pause: "PAUSE",
      pauseReq: "PAUSE REQUESTED…",
      stop: "STOP",
      stopReq: "STOP REQUESTED…",
      estopNote: "FabSBP software stop only. Keep the machine in sight and hardware E-Stop within reach.",
      probeTitle: "Z-Probe Confirmation (R-041)",
      chkPlate: "Z touch plate placed flat beneath the cutter",
      chkClip: "Alligator clip attached securely to cutter / spindle",
      targetLabel: "Target Z0 surface:",
      obsLabel: "Observed surface beneath the touch plate:",
      stock: "Stock top",
      spoil: "Spoilboard",
      cancel: "Cancel",
      confirmProbe: "Start Z-Probe",
      targetSummary: "Target surface: {target} · Job expects: {expected}",
      mismatchWarn: "Warning: target surface differs from loaded job requirement.",
      noJob: "No loaded program",
      jobPrefix: "Program: "
    }
  };

  let csrfToken = "";
  let locale = "fr";
  let units = "mm";
  let latestState = null;
  let lastFreshPerfMs = 0;
  let pollSequence = 0;
  let appliedPoll = 0;
  let pollTimer = null;
  let staleTimer = null;
  let jogMode = "step";
  let selectedStepIdx = 1;
  let activeHold = null;
  let uncertainLocked = false;
  let stopRequestedUi = false;
  let stopRequestsInFlight = 0;
  let modalContextHash = "";
  let modalEpoch = null;
  let modalTargetSurfaceRaw = null;
  let modalObservedKind = null;
  let probe = null;
  let surfaceWireMap = { stock: "stock_top", spoil: "spoilboard" };

  const el = (id) => document.getElementById(id);

  function t(key) {
    const dict = I18N[locale] || I18N.fr;
    return dict[key] || I18N.fr[key] || key;
  }

  function makeNonce() {
    const bytes = new Uint8Array(16);
    crypto.getRandomValues(bytes);
    return Array.from(bytes, (b) => b.toString(16).padStart(2, "0")).join("");
  }

  function classifySurface(raw) {
    const s = String(raw || "").toLowerCase();
    if (s.includes("spoil") || s.includes("martyr") || s.includes("bed") || s.includes("table")) {
      surfaceWireMap.spoil = raw;
      return "spoil";
    }
    if (raw) {
      surfaceWireMap.stock = raw;
    }
    return "stock";
  }

  function surfaceLabel(raw) {
    return classifySurface(raw) === "spoil" ? t("spoil") : t("stock");
  }

  function isJobActive(lc) {
    const s = String(lc || "").toLowerCase();
    return s.includes("running") || s.includes("pause") || s.includes("manual") || s.includes("resume");
  }

  function isStale() {
    return !latestState || (performance.now() - lastFreshPerfMs > STALE_LIMIT_MS);
  }

  function canMove() {
    if (!latestState || isStale() || uncertainLocked || stopRequestedUi) return false;
    if (!latestState.connected || latestState.has_alarm) return false;
    if (isJobActive(latestState.lifecycle)) return false;
    return true;
  }

  function formatCoord(valMm) {
    if (units === "in") {
      return (valMm / 25.4).toFixed(4);
    }
    return Number(valMm).toFixed(2);
  }

  function renderSteps() {
    const box = el("step-selector");
    box.innerHTML = "";
    if (jogMode !== "step") {
      box.classList.add("hidden");
      return;
    }
    box.classList.remove("hidden");
    const arr = units === "in" ? STEPS_IN : STEPS_MM;
    arr.forEach((v, idx) => {
      const b = document.createElement("button");
      b.type = "button";
      b.className = "btn" + (idx === selectedStepIdx ? " active" : "");
      b.textContent = v + " " + units;
      b.addEventListener("click", () => {
        selectedStepIdx = idx;
        renderSteps();
      });
      box.appendChild(b);
    });
  }

  function updateUi() {
    document.documentElement.lang = locale;
    el("logout-btn").textContent = t("logout");
    el("t-pos-title").textContent = t("posTitle");
    el("t-jog-title").textContent = t("jogTitle");
    el("mode-step-btn").textContent = t("modeStep");
    el("mode-hold-btn").textContent = t("modeHold");
    el("open-probe-btn").textContent = t("probeBtn");
    el("estop-note").textContent = t("estopNote");
    el("ack-uncertain-btn").textContent = t("ackBtn");

    const stale = isStale();
    const staleBanner = el("stale-banner");
    if (stale && latestState) {
      staleBanner.textContent = t("staleMsg");
      staleBanner.classList.remove("hidden");
      if (activeHold) {
        abortActiveHold();
      }
    } else {
      staleBanner.classList.add("hidden");
    }

    if (!latestState) return;

    const modeBadge = el("mode-badge");
    modeBadge.textContent = latestState.live_mode
      ? t("live") + " L" + latestState.authority_level
      : t("sim");
    modeBadge.className = "badge " + (latestState.live_mode ? "live" : "sim");

    const connBadge = el("conn-badge");
    connBadge.textContent = latestState.connected ? t("connected") : t("disconnected");
    connBadge.className = "badge " + (latestState.connected ? "ok" : "err");

    const ctrlBadge = el("ctrl-badge");
    const isMob = latestState.active_controller === "mobile";
    ctrlBadge.textContent = isMob ? t("ctrlMobile") : t("ctrlDesktop");
    ctrlBadge.className = "badge " + (isMob ? "ok" : "");
    if (activeHold && latestState.control_epoch !== activeHold.epoch) {
      abortActiveHold();
    }

    el("job-line").textContent = latestState.loaded_job_name
      ? t("jobPrefix") + latestState.loaded_job_name
      : t("noJob");

    const alarmBanner = el("alarm-banner");
    if (latestState.has_alarm) {
      alarmBanner.textContent = latestState.alarm_message || "ALARM";
      alarmBanner.classList.remove("hidden");
    } else {
      alarmBanner.classList.add("hidden");
    }

    el("units-badge").textContent = units;
    el("wcs-x").textContent = formatCoord(latestState.work_pos_mm.x);
    el("wcs-y").textContent = formatCoord(latestState.work_pos_mm.y);
    el("wcs-z").textContent = formatCoord(latestState.work_pos_mm.z);
    el("mcs-x").textContent = "M " + formatCoord(latestState.machine_pos_mm.x);
    el("mcs-y").textContent = "M " + formatCoord(latestState.machine_pos_mm.y);
    el("mcs-z").textContent = "M " + formatCoord(latestState.machine_pos_mm.z);

    const xyBadge = el("trust-xy-badge");
    xyBadge.textContent = latestState.xy_origin_trusted ? t("xyOk") : t("xyWarn");
    xyBadge.className = "badge " + (latestState.xy_origin_trusted ? "ok" : "warn");

    const zBadge = el("trust-z-badge");
    zBadge.textContent = latestState.z_reference_trusted
      ? t("zOk") + (latestState.z_reference_surface ? " (" + surfaceLabel(latestState.z_reference_surface) + ")" : "")
      : t("zWarn");
    zBadge.className = "badge " + (latestState.z_reference_trusted ? "ok" : "warn");

    const lcStr = String(latestState.lifecycle || "idle");
    el("lifecycle-badge").textContent = lcStr.toUpperCase();
    if (!stopRequestsInFlight && !isJobActive(lcStr) && !latestState.moving) {
      stopRequestedUi = false;
    }
    if (isJobActive(lcStr) || latestState.has_alarm || !latestState.connected) {
      el("probe-modal").classList.add("hidden");
    }

    const movable = canMove();
    document.querySelectorAll(".jog-pad").forEach((btn) => {
      btn.disabled = !movable;
    });
    el("open-probe-btn").disabled = !movable || !latestState.z_plate_enabled;

    if (isJobActive(lcStr)) {
      el("jog-hint").textContent = t("jobLockHint");
    } else {
      el("jog-hint").textContent = jogMode === "step" ? t("stepHint") : t("holdHint");
    }

    const pauseBtn = el("pause-btn");
    const running = lcStr.toLowerCase().includes("running");
    pauseBtn.disabled = !running || latestState.pause_requested;
    pauseBtn.textContent = latestState.pause_requested ? t("pauseReq") : t("pause");

    const stopBtn = el("stop-btn");
    stopBtn.textContent = stopRequestedUi ? t("stopReq") : t("stop");
  }

  function flagUncertainReception() {
    uncertainLocked = true;
    el("uncertain-text").textContent = t("uncertainMsg");
    el("uncertain-banner").classList.remove("hidden");
    updateUi();
  }

  function showCmdError(msg) {
    const b = el("cmd-error-banner");
    if (!msg) {
      b.classList.add("hidden");
      return;
    }
    b.textContent = msg;
    b.classList.remove("hidden");
  }

  async function apiPost(path, payload, markUncertainOnNetworkFail) {
    showCmdError("");
    let res;
    try {
      res = await fetch(path, {
        method: "POST",
        credentials: "same-origin",
        headers: {
          "Content-Type": "application/json",
          "X-FabSBP-Control-Epoch": String(latestState?.control_epoch ?? ""),
          "X-FabSBP-CSRF": csrfToken
        },
        body: JSON.stringify(payload || {})
      });
    } catch (_err) {
      if (markUncertainOnNetworkFail) {
        flagUncertainReception();
      }
      return { ok: false, networkError: true };
    }
    if (res.status === 401) {
      enterLoggedOut("Session expirée ou révoquée par le poste principal.");
      return { ok: false, status: 401 };
    }
    let data = {};
    try { data = await res.json(); } catch (_e) {}
    if (!res.ok) {
      showCmdError(data.error || ("HTTP " + res.status));
      return { ok: false, status: res.status, data };
    }
    return { ok: true, status: res.status, data };
  }

  async function pollState() {
    const seq = ++pollSequence;
    const started = performance.now();
    try {
      const res = await fetch("/api/state", {
        method: "GET",
        credentials: "same-origin",
        cache: "no-store"
      });
      if (seq <= appliedPoll) return;
      if (res.status === 401) {
        enterLoggedOut("Session fermée, expirée ou révoquée.");
        return;
      }
      if (!res.ok) return;
      const st = await res.json();
      if (seq <= appliedPoll) return;
      appliedPoll = seq;
      const hdrCsrf = res.headers.get("X-FabSBP-CSRF");
      if (hdrCsrf) csrfToken = hdrCsrf;
      if (probe && probe.id !== null && seq > probe.acceptedPoll && st.active_probe_id !== probe.id) probe = null;
      const prevUnits = units;
      latestState = st;
      locale = String(st.locale || "fr").toLowerCase().startsWith("en") ? "en" : "fr";
      units = String(st.display_units || "mm").toLowerCase().startsWith("in") ? "in" : "mm";
      lastFreshPerfMs = Number.isFinite(st.telemetry_age_ms) ? started - st.telemetry_age_ms : -Infinity;
      if (prevUnits !== units) renderSteps();
      updateUi();
    } catch (_e) {
      updateUi();
    }
  }

  function enterCockpit() {
    el("login-view").classList.add("hidden");
    el("cockpit-view").classList.remove("hidden");
    el("sticky-bar").classList.remove("hidden");
    renderSteps();
    pollState();
    if (pollTimer) clearInterval(pollTimer);
    if (staleTimer) clearInterval(staleTimer);
    pollTimer = setInterval(pollState, POLL_MS);
    staleTimer = setInterval(updateUi, 100);
  }

  function enterLoggedOut(msg) {
    abortActiveHold();
    probe = null;
    appliedPoll = ++pollSequence;
    if (pollTimer) { clearInterval(pollTimer); pollTimer = null; }
    if (staleTimer) { clearInterval(staleTimer); staleTimer = null; }
    csrfToken = "";
    latestState = null;
    el("cockpit-view").classList.add("hidden");
    el("sticky-bar").classList.add("hidden");
    el("probe-modal").classList.add("hidden");
    el("login-view").classList.remove("hidden");
    el("pwd-input").value = "";
    const errEl = el("login-error");
    if (msg) {
      errEl.textContent = msg;
      errEl.classList.remove("hidden");
    } else {
      errEl.classList.add("hidden");
    }
  }

  async function sendStepJog(axis, dir) {
    if (!canMove()) return;
    const arr = units === "in" ? STEPS_IN : STEPS_MM;
    const stepVal = arr[selectedStepIdx] || arr[0];
    const stepMm = (units === "in" ? stepVal * 25.4 : stepVal) * dir;
    await apiPost("/api/jog/step", {
      axis,
      step_mm: stepMm,
      request_nonce: makeNonce()
    }, true);
    pollState();
  }

  function sendStopKeepalive(gestureId) {
    if (!csrfToken) return;
    fetch("/api/jog/hold/stop", {
      method: "POST",
      credentials: "same-origin",
      headers: {
        "Content-Type": "application/json",
        "X-FabSBP-CSRF": csrfToken
      },
      body: JSON.stringify({ gesture_id: gestureId }),
      keepalive: true
    }).catch(() => {});
  }

  function abortMobileProbeOnLoss() {
    if (!probe || !csrfToken) return;
    const nonce = probe.nonce;
    probe = null;
    fetch("/api/probe-z/cancel", {
      method: "POST",
      credentials: "same-origin",
      headers: {
        "Content-Type": "application/json",
        "X-FabSBP-CSRF": csrfToken
      },
      body: JSON.stringify({ request_nonce: nonce }),
      keepalive: true
    }).catch(() => {});
  }

  function abortActiveHold() {
    if (!activeHold) return;
    const h = activeHold;
    h.stopped = true;
    activeHold = null;
    if (h.timer) clearInterval(h.timer);
    if (h.button) h.button.classList.remove("holding");
    sendStopKeepalive(h.gestureId);
  }

  async function startHoldJog(btn, pointerId, axis, dir) {
    if (!canMove()) return;
    if (activeHold) {
      abortActiveHold();
      return;
    }
    const gestureId = makeNonce();
    const holdState = { pointerId, gestureId, epoch: latestState.control_epoch, leaseId: null, timer: null, button: btn, stopped: false };
    activeHold = holdState;
    btn.classList.add("holding");

    const res = await apiPost("/api/jog/hold/start", { axis, dir, gesture_id: gestureId }, false);
    if (!res.ok || activeHold !== holdState || holdState.stopped) {
      if (activeHold === holdState) {
        abortActiveHold();
      }
      return;
    }
    holdState.leaseId = res.data.lease_id;
    holdState.timer = setInterval(async () => {
      if (activeHold !== holdState) return;
      if (!canMove()) {
        abortActiveHold();
        return;
      }
      const r = await apiPost("/api/jog/hold/renew", {
        lease_id: holdState.leaseId,
        gesture_id: holdState.gestureId
      }, false);
      if (!r.ok && activeHold === holdState) {
        abortActiveHold();
      }
    }, HOLD_RENEW_MS);
  }

  document.querySelectorAll(".jog-pad").forEach((btn) => {
    const axis = btn.getAttribute("data-axis");
    const dir = Number(btn.getAttribute("data-dir"));

    btn.addEventListener("contextmenu", (e) => e.preventDefault());

    btn.addEventListener("pointerdown", (e) => {
      e.preventDefault();
      if (jogMode === "step") {
        sendStepJog(axis, dir);
        return;
      }
      if (activeHold) {
        abortActiveHold();
        return;
      }
      try { btn.setPointerCapture(e.pointerId); } catch (_err) {}
      startHoldJog(btn, e.pointerId, axis, dir);
    });

    const stopEvents = ["pointerup", "pointercancel", "lostpointercapture"];
    stopEvents.forEach((evName) => {
      btn.addEventListener(evName, () => {
        if (activeHold) abortActiveHold();
      });
    });
  });

  window.addEventListener("touchstart", (e) => {
    if (activeHold && e.touches && e.touches.length > 1) {
      abortActiveHold();
    }
  }, { passive: true });
  window.addEventListener("touchcancel", () => abortActiveHold());
  window.addEventListener("blur", () => { abortActiveHold(); abortMobileProbeOnLoss(); });
  window.addEventListener("pagehide", () => { abortActiveHold(); abortMobileProbeOnLoss(); });
  document.addEventListener("visibilitychange", () => {
    if (document.hidden) {
      abortActiveHold();
      abortMobileProbeOnLoss();
    }
  });

  el("mode-step-btn").addEventListener("click", () => {
    abortActiveHold();
    jogMode = "step";
    el("mode-step-btn").classList.add("active");
    el("mode-hold-btn").classList.remove("active");
    renderSteps();
    updateUi();
  });

  el("mode-hold-btn").addEventListener("click", () => {
    abortActiveHold();
    jogMode = "hold";
    el("mode-hold-btn").classList.add("active");
    el("mode-step-btn").classList.remove("active");
    renderSteps();
    updateUi();
  });

  el("ack-uncertain-btn").addEventListener("click", () => {
    uncertainLocked = false;
    el("uncertain-banner").classList.add("hidden");
    pollState();
  });

  el("pause-btn").addEventListener("click", async () => {
    await apiPost("/api/job/pause", {}, true);
    pollState();
  });

  el("stop-btn").addEventListener("click", async () => {
    if (activeHold?.timer) clearInterval(activeHold.timer);
    activeHold?.button.classList.remove("holding");
    activeHold = null;
    probe = null;
    stopRequestsInFlight++;
    stopRequestedUi = true;
    updateUi();
    try {
      await apiPost("/api/job/stop", {}, true);
      await pollState();
    } finally {
      stopRequestsInFlight--;
      updateUi();
    }
  });

  function refreshProbeTargetUi() {
    if (!latestState) return;
    const isSpoil = classifySurface(modalTargetSurfaceRaw) === "spoil";
    el("tgt-stock-btn").classList.toggle("active", !isSpoil);
    el("tgt-spoil-btn").classList.toggle("active", isSpoil);
    const targetLbl = surfaceLabel(modalTargetSurfaceRaw);
    const expectedLbl = surfaceLabel(latestState.expected_job_z_surface);
    el("probe-summary").textContent = t("targetSummary")
      .replace("{target}", targetLbl)
      .replace("{expected}", expectedLbl);
    const mismatch = latestState.loaded_job_name &&
      classifySurface(modalTargetSurfaceRaw) !== classifySurface(latestState.expected_job_z_surface);
    const mmEl = el("probe-mismatch");
    if (mismatch) {
      mmEl.textContent = latestState.live_mode && latestState.authority_level === 6
        ? (locale === "fr" ? "Essai à vide : vérifiez la hauteur du Z0 manuel avant le départ." : "Air run: verify manual Z zero height before starting.")
        : t("mismatchWarn");
      mmEl.classList.remove("hidden");
    } else {
      mmEl.classList.add("hidden");
    }
  }

  el("open-probe-btn").addEventListener("click", () => {
    if (!canMove() || !latestState || probe) return;
    classifySurface(latestState.target_z_surface);
    classifySurface(latestState.expected_job_z_surface);
    modalContextHash = latestState.probe_context_hash;
    modalEpoch = latestState.control_epoch;
    modalTargetSurfaceRaw = latestState.target_z_surface;
    modalObservedKind = null;
    el("chk-plate").checked = false;
    el("chk-clip").checked = false;
    el("obs-stock-btn").classList.remove("active");
    el("obs-spoil-btn").classList.remove("active");

    el("t-probe-title").textContent = t("probeTitle");
    el("t-target-label").textContent = t("targetLabel");
    el("tgt-stock-btn").textContent = t("stock");
    el("tgt-spoil-btn").textContent = t("spoil");
    el("t-chk-plate").textContent = t("chkPlate");
    el("t-chk-clip").textContent = t("chkClip");
    el("t-obs-label").textContent = t("obsLabel");
    el("obs-stock-btn").textContent = t("stock");
    el("obs-spoil-btn").textContent = t("spoil");
    el("cancel-probe-btn").textContent = t("cancel");
    el("confirm-probe-btn").textContent = t("confirmProbe");

    refreshProbeTargetUi();
    el("probe-modal").classList.remove("hidden");
  });

  el("tgt-stock-btn").addEventListener("click", () => {
    modalTargetSurfaceRaw = surfaceWireMap.stock;
    refreshProbeTargetUi();
  });
  el("tgt-spoil-btn").addEventListener("click", () => {
    modalTargetSurfaceRaw = surfaceWireMap.spoil;
    refreshProbeTargetUi();
  });

  el("obs-stock-btn").addEventListener("click", () => {
    modalObservedKind = "stock";
    el("obs-stock-btn").classList.add("active");
    el("obs-spoil-btn").classList.remove("active");
  });
  el("obs-spoil-btn").addEventListener("click", () => {
    modalObservedKind = "spoil";
    el("obs-spoil-btn").classList.add("active");
    el("obs-stock-btn").classList.remove("active");
  });
  el("cancel-probe-btn").addEventListener("click", () => {
    el("probe-modal").classList.add("hidden");
  });

  el("confirm-probe-btn").addEventListener("click", async () => {
    if (!canMove() || !modalObservedKind || modalEpoch !== latestState.control_epoch || modalContextHash !== latestState.probe_context_hash) {
      showCmdError(t("obsLabel"));
      return;
    }
    const observedWire = modalObservedKind === "spoil" ? surfaceWireMap.spoil : surfaceWireMap.stock;
    el("probe-modal").classList.add("hidden");
    const ticket = { nonce: makeNonce(), id: null, acceptedPoll: 0 };
    probe = ticket;
    const res = await apiPost("/api/probe-z", {
      target_surface: modalTargetSurfaceRaw,
      observed_surface: observedWire,
      plate_confirmed: el("chk-plate").checked,
      clip_confirmed: el("chk-clip").checked,
      expected_context_hash: modalContextHash,
      request_nonce: ticket.nonce
    }, true);
    if (probe === ticket) {
      if (res.ok) {
        ticket.id = res.data.probe_id;
        ticket.acceptedPoll = pollSequence;
      } else if (!res.networkError) probe = null;
    }
    pollState();
  });

  el("logout-btn").addEventListener("click", async () => {
    await apiPost("/api/auth/logout", {}, false);
    enterLoggedOut("");
  });

  el("login-form").addEventListener("submit", async (e) => {
    e.preventDefault();
    const errEl = el("login-error");
    errEl.classList.add("hidden");
    const password = el("pwd-input").value;
    const deviceLabel = el("label-input").value || navigator.platform || "Mobile";
    try {
      const res = await fetch("/api/auth/login", {
        method: "POST",
        credentials: "same-origin",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ password, device_label: deviceLabel })
      });
      let data = {};
      try { data = await res.json(); } catch (_err) {}
      if (!res.ok) {
        errEl.textContent = data.error || ("HTTP " + res.status);
        errEl.classList.remove("hidden");
        return;
      }
      csrfToken = data.csrf_token || "";
      locale = String(data.locale || "fr").toLowerCase().startsWith("en") ? "en" : "fr";
      units = String(data.display_units || "mm").toLowerCase().startsWith("in") ? "in" : "mm";
      enterCockpit();
    } catch (_err) {
      errEl.textContent = "Erreur de liaison HTTPS avec le démon FabSBP.";
      errEl.classList.remove("hidden");
    }
  });
})();
</script>
</body>
</html>
"#;
