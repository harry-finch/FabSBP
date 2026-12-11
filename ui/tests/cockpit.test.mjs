import assert from 'node:assert/strict';
import test from 'node:test';
import { setTimeout as wait } from 'node:timers/promises';
import { resolve } from 'node:path';
import { build } from 'vite';

// Compile the same client-side Svelte runes as the desktop UI, without a WebView or a daemon.
async function loadClientModule(file, instance = '') {
  const result = await build({
    logLevel: 'error',
    build: { write: false, lib: { entry: resolve(file), formats: ['es'] } },
  });
  const bundle = (Array.isArray(result) ? result[0] : result).output.find(chunk => chunk.isEntry);
  return import('data:text/javascript;base64,' + Buffer.from(bundle.code).toString('base64') + '#' + instance);
}

const { mock } = await loadClientModule('src/lib/mockMachine.svelte.ts');
const { segmentRpm, chipLoad } = await loadClientModule('src/lib/chipLoad.ts');

test('Resume stays unavailable until the simulated hold is confirmed', async () => {
  mock.selectScenario('running');
  try {
    mock.requestPause();
    assert.equal(mock.pauseStatus, 'requested');
    assert.equal(mock.canStart, false);
    assert.ok(mock.blockingIssues.some(issue => issue.id === 'pause_requested_pending'));
    mock.requestStartOrResume();
    assert.equal(mock.executionLifecycle, 'PauseRequested');
    await wait(400);
    assert.equal(mock.pauseStatus, 'confirmed');
    assert.equal(mock.canStart, true);
    mock.requestStartOrResume();
    assert.equal(mock.executionLifecycle, 'Running');
  } finally {
    mock.selectScenario('empty');
  }
});

test('Z surface guidance and Start agree in simulation and in an unlocked air run', () => {
  mock.selectScenario('setup');
  try {
    mock.establishedZSurface = 'spoilboard';
    assert.ok(mock.blockingIssues.some(issue => issue.id === 'z_surface_mismatch'));
    assert.equal(mock.canStart, false);
    mock.liveMode = true;
    assert.equal(mock.canStart, false);
    mock.liveDryRunUnlocked = true;
    assert.deepEqual(mock.blockingIssues.map(issue => issue.id), []);
    assert.equal(mock.canStart, true);
    mock.liveSpindleUnlocked = true;
    assert.ok(mock.blockingIssues.some(issue => issue.id === 'z_surface_mismatch'));
    assert.equal(mock.canStart, false);
    mock.liveSpindleUnlocked = false;
    mock.zRefTrusted = false;
    assert.equal(mock.canStart, false);
    assert.ok(mock.blockingIssues.some(issue => issue.id === 'z_ref_missing'));
  } finally {
    mock.liveSpindleUnlocked = false;
    mock.liveMode = false;
    mock.liveDryRunUnlocked = false;
    mock.selectScenario('empty');
  }
});

test('An older Running snapshot cannot cancel a locally requested pause', () => {
  mock.selectScenario('running');
  const snapshot = {
    live_mode: true, live_dry_run_unlocked: true, controller_state: {},
    machine_state: { homed_axes: { X: 'Trusted', Y: 'Trusted' }, xy_work_origin_trust: 'Trusted', z_reference_trust: 'Trusted' },
    resolved_requirements: mock.resolvedRequirements, workflow: mock.workflow,
    execution_state: { lifecycle: 'Running' },
  };
  try {
    mock.pauseRequestPending = true;
    mock.syncFromDaemon(snapshot, null);
    assert.equal(mock.pauseStatus, 'requested');
    assert.equal(mock.canStart, false);
    assert.equal(mock.canPause, false);
    snapshot.execution_state.lifecycle = 'PauseConfirmed';
    mock.syncFromDaemon(snapshot, null);
    assert.equal(mock.pauseStatus, 'confirmed');
    assert.equal(mock.canStart, true);
  } finally {
    mock.liveMode = false;
    mock.liveDryRunUnlocked = false;
    mock.selectScenario('empty');
  }
});

test('Clearing a numeric override restores only the inspected segment RPM', () => {
  assert.equal(segmentRpm(undefined, null).value, null);
  assert.equal(segmentRpm(null, 6000).value, 6000);
  assert.equal(segmentRpm(12000, 6000).value, 12000);
  assert.equal(segmentRpm(0, 6000).value, null);
  assert.equal(chipLoad(2400, segmentRpm(12000, null).value, 2), 0.1);
  assert.equal(chipLoad(2400, segmentRpm(undefined, 6000).value, 2), 0.2);
  assert.equal(chipLoad(2400, 6000, undefined), null);
  assert.equal(chipLoad(2400, 6000, 1.5), null);
});

test('Starting a file requires fresh PPE and emergency-stop checks; cancel and double clicks send no extra start', async () => {
  mock.selectScenario('setup');
  try {
    const cancelled = mock.requestStartOrResume();
    assert.equal(mock.confirmation.kind, 'start');
    assert.equal(mock.confirmation.file, mock.loadedJob.name);
    mock.confirmation.protection = true;
    mock.finishConfirmation(true);
    assert.equal(mock.situation, 'ready');
    assert.equal(mock.confirmationReady, false);
    await mock.requestStartOrResume(); // second click while the first prompt is open
    mock.finishConfirmation(false);
    await cancelled;
    assert.equal(mock.situation, 'ready');

    const confirmed = mock.requestStartOrResume();
    assert.equal(mock.confirmation.protection, false);
    assert.equal(mock.confirmation.emergencyStop, false);
    mock.confirmation.emergencyStop = true;
    assert.equal(mock.confirmationReady, false);
    mock.confirmation.protection = true;
    assert.equal(mock.confirmationReady, true);
    mock.finishConfirmation(true);
    mock.finishConfirmation(true);
    await confirmed;
    assert.equal(mock.situation, 'running');
    assert.equal(mock.confirmation, null);
  } finally {
    mock.finishConfirmation(false);
    mock.selectScenario('empty');
  }
});

test('Probe compares the operator’s observed surface, the selection and the job before establishing Z0', async () => {
  mock.selectScenario('setup');
  try {
    for (const [needed, other] of [['stock_top', 'spoilboard'], ['spoilboard', 'stock_top']]) {
      mock.loadedJob = { ...mock.loadedJob, declaredZSurface: needed };
      mock.establishedZSurface = other;
      mock.zRefTrusted = false;
      mock.setZSurface(other);
      const mismatch = mock.probeZPlate();
      assert.equal(mock.confirmation.expected, needed);
      mock.confirmation.plateAndClip = true;
      mock.confirmation.observed = other;
      assert.equal(mock.confirmationReady, false);
      mock.finishConfirmation(false);
      await mismatch;
      mock.setZSurface(needed);
      assert.equal(mock.establishedZSurface, other);
      assert.equal(mock.zRefTrusted, false);

      const probe = mock.probeZPlate();
      assert.equal(mock.confirmation.observed, null);
      mock.confirmation.observed = needed;
      assert.equal(mock.confirmationReady, false);
      mock.confirmation.plateAndClip = true;
      mock.confirmation.observed = other;
      mock.finishConfirmation(true);
      assert.equal(mock.zRefTrusted, false);
      assert.equal(mock.confirmationReady, false);
      mock.confirmation.observed = needed;
      assert.equal(mock.confirmationReady, true);
      mock.finishConfirmation(true);
      await probe;
      assert.equal(mock.zRefTrusted, true);
      assert.equal(mock.establishedZSurface, needed);
    }
  } finally {
    mock.finishConfirmation(false);
    mock.selectScenario('empty');
  }
});

test('Changed position, file, IN4 or authority invalidates an open confirmation', async () => {
  mock.selectScenario('setup');
  try {
    for (const change of ['position', 'file', 'in4', 'mode']) {
      mock.liveMode = true;
      mock.liveDryRunUnlocked = true;
      mock.in4Stop = false;
      const start = mock.requestStartOrResume();
      mock.confirmation.protection = true;
      mock.confirmation.emergencyStop = true;
      mock.confirmation.spindleKey = true;
      if (change === 'position') mock.workX += 1;
      if (change === 'file') mock.loadedJob = { ...mock.loadedJob, name: 'changed.sbp' };
      if (change === 'in4') mock.in4Stop = true;
      if (change === 'mode') mock.liveMode = false;
      mock.finishConfirmation(true);
      await start;
      assert.equal(mock.situation, 'ready');
      assert.equal(mock.confirmation, null);
    }
    mock.liveMode = true;
    mock.in1ZPlateHigh = false;
    await mock.probeZPlate();
    assert.equal(mock.confirmation, null);
  } finally {
    mock.finishConfirmation(false);
    mock.liveMode = false;
    mock.liveDryRunUnlocked = false;
    mock.in4Stop = false;
    mock.in1ZPlateHigh = true;
    mock.selectScenario('empty');
  }
});

test('Stop cancels an open dry-run prompt; guided recovery cannot probe after cancellation', async () => {
  mock.selectScenario('setup');
  try {
    mock.liveMode = true;
    mock.liveDryRunUnlocked = true;
    const start = mock.requestStartOrResume();
    assert.equal(mock.confirmation.kind, 'start');
    mock.requestStop();
    await start;
    assert.equal(mock.confirmation, null);
    assert.equal(mock.situation, 'ready');

    const stopped = mock.requestStartOrResume();
    mock.confirmation.protection = true;
    mock.confirmation.emergencyStop = true;
    mock.confirmation.spindleKey = true;
    mock.finishConfirmation(true);
    mock.requestStop();
    await stopped;
    assert.equal(mock.situation, 'ready');

    mock.liveMode = false;
    mock.selectScenario('recovery');
    mock.recoveryChecks = { tool: true, stock: true, rehome: true, clearPath: true };
    const recovery = mock.completeGuidedRecovery();
    assert.equal(mock.confirmation.kind, 'probe');
    mock.finishConfirmation(false);
    await recovery;
    assert.equal(mock.zRefTrusted, false);
    assert.equal(mock.scenario, 'recovery');

    const prepared = mock.completeGuidedRecovery();
    mock.confirmation.plateAndClip = true;
    mock.confirmation.observed = mock.confirmation.surface;
    mock.finishConfirmation(true);
    await wait(0);
    assert.equal(mock.confirmation.kind, 'start');
    assert.equal(mock.confirmationReady, false);
    mock.finishConfirmation(false);
    await prepared;
    assert.equal(mock.zRefTrusted, true);
    assert.equal(mock.scenario, 'recovery');
  } finally {
    mock.finishConfirmation(false);
    mock.liveMode = false;
    mock.liveDryRunUnlocked = false;
    mock.selectScenario('empty');
  }
});

test('Desktop command transport receives a single probe or start only after explicit consent', async () => {
  const preview = {
    source_file: 'atelier.sbp', bounds_min_mm: [0, 0, 0], bounds_max_mm: [10, 10, 10],
    total_events: 8, planned_duration_s: 30, declared_z_surface: null,
  };
  const snapshot = {
    daemon_pid: 123, has_job_preview: true, preview_revision: 1, live_mode: true,
    live_dry_run_unlocked: true, live_moving: false, controller_state: { reported_inputs: { 1: true } },
    machine_state: { homed_axes: { X: 'Trusted', Y: 'Trusted' }, xy_work_origin_trust: 'Trusted', z_reference_trust: 'Trusted' },
    resolved_requirements: { ...mock.resolvedRequirements, required_z_surface: 'stock_top' },
    workflow: mock.workflow, execution_state: { lifecycle: 'Idle' },
  };
  const commands = [];
  globalThis.window = { __TAURI_INTERNALS__: { invoke: async (method, { payload }) => {
    assert.equal(method, 'daemon_request');
    if (payload.kind === 'load_sbp_file') return { kind: 'job_loaded', data: { snapshot, preview } };
    commands.push(payload);
    return { kind: 'snapshot', data: snapshot };
  } } };
  try {
    const { mock: desktop } = await loadClientModule('src/lib/mockMachine.svelte.ts', 'mocked-desktop');
    await desktop.loadDiskSbpFile('atelier.sbp');
    desktop.syncFromDaemon(snapshot, preview);
    desktop.setZSurface('spoilboard');
    const probe = desktop.probeZPlate();
    assert.equal(desktop.confirmation.expected, 'stock_top'); // profile fallback
    desktop.confirmation.plateAndClip = true;
    desktop.confirmation.observed = 'stock_top';
    assert.equal(desktop.confirmationReady, false);
    desktop.confirmation.observed = 'spoilboard';
    assert.equal(desktop.confirmationReady, true); // explicit surface for a dry run
    assert.deepEqual(commands, []);
    desktop.finishConfirmation(true);
    await probe;
    assert.deepEqual(commands, [{ kind: 'sim_set_z_reference', surface: 'spoilboard', method: 'motorized_z_plate' }]);

    const cancelled = desktop.requestStartOrResume();
    desktop.finishConfirmation(false);
    await cancelled;
    const start = desktop.requestStartOrResume();
    assert.equal(desktop.confirmation.spindleKeyMode, 'off');
    desktop.confirmation.protection = true;
    desktop.confirmation.emergencyStop = true;
    assert.equal(desktop.confirmationReady, false);
    desktop.finishConfirmation(true);
    assert.equal(commands.length, 1);
    desktop.confirmation.spindleKey = true;
    assert.equal(desktop.confirmationReady, true);
    desktop.finishConfirmation(true);
    await start;
    assert.deepEqual(commands.slice(1), [{ kind: 'sim_start_job' }]);
  } finally {
    delete globalThis.window;
  }
});

test('A rejected dust command shows the daemon error and preserves the last relay state', async () => {
  const commands = [];
  const refusal = 'Aspiration refusée : confirmation en attente.';
  globalThis.window = { __TAURI_INTERNALS__: { invoke: async (method, { payload }) => {
    assert.equal(method, 'daemon_request');
    commands.push(payload);
    throw refusal;
  } } };
  try {
    const { mock: desktop, ui } = await loadClientModule('tests/cockpit-client.ts', 'dust-refusal');
    desktop.liveMode = true;
    desktop.situation = 'ready';
    for (const active of [false, true]) {
      desktop.dustActive = active;
      ui.toasts = [];
      await desktop.toggleDust();
      assert.deepEqual(ui.toasts.map(toast => toast.text), [refusal]);
      assert.equal(desktop.dustActive, active);
    }
    assert.deepEqual(commands, [
      { kind: 'sim_toggle_dust', active: true },
      { kind: 'sim_toggle_dust', active: false },
    ]);
  } finally {
    delete globalThis.window;
  }
});

test('Disconnect reports the daemon warning until the controller confirms outputs off', async () => {
  const warning = 'Coupure sorties non confirmée (ST50[49] = 0x09).';
  const snapshot = { live_mode: false, live_outputs_disarm_state: 'unconfirmed_unknown', live_last_error: warning };
  globalThis.window = { __TAURI_INTERNALS__: { invoke: async (method, { payload }) => {
    assert.equal(method, 'daemon_request');
    assert.deepEqual(payload, { kind: 'live_disconnect' });
    return { kind: 'snapshot', data: snapshot };
  } } };
  try {
    const { mock: desktop, ui, t } = await loadClientModule('tests/cockpit-client.ts', 'disconnect');
    await desktop.disconnectLive();
    assert.deepEqual(ui.toasts.map(toast => toast.text), [warning]);
    snapshot.live_last_error = null;
    ui.toasts = [];
    await desktop.disconnectLive();
    assert.deepEqual(ui.toasts.map(toast => toast.text), [t('trust.spindleLiveUnconfirmedTip')]);
    snapshot.live_outputs_disarm_state = 'confirmed_off';
    ui.toasts = [];
    await desktop.disconnectLive();
    assert.deepEqual(ui.toasts.map(toast => toast.text), [t('trust.disconnectedToast')]);
  } finally {
    delete globalThis.window;
  }
});

test('Dust confirmation identifies the relay in live mode and the simulation on desktop', async () => {
  const snapshot = { live_mode: true };
  globalThis.window = { __TAURI_INTERNALS__: { invoke: async () => ({ kind: 'snapshot', data: snapshot }) } };
  try {
    const { mock: desktop, ui, t } = await loadClientModule('tests/cockpit-client.ts', 'dust-success');
    desktop.situation = 'ready';
    for (const [live, wasActive, message] of [
      [true, false, 'trust.dustRelayOnToast'],
      [true, true, 'trust.dustRelayOffToast'],
      [false, false, 'trust.dustOnToast'],
      [false, true, 'trust.dustOffToast'],
    ]) {
      snapshot.live_mode = live;
      desktop.dustActive = wasActive;
      ui.toasts = [];
      await desktop.toggleDust();
      assert.deepEqual(ui.toasts.map(toast => toast.text), [t(message, { pin: 'OUT5' })]);
    }
  } finally {
    delete globalThis.window;
  }
});

test('Scenario change and explicit Z0 clear a pending Z surface selection', () => {
  mock.selectScenario('setup');
  try {
    const initial = mock.establishedZSurface;
    const other = initial === 'stock_top' ? 'spoilboard' : 'stock_top';
    mock.setZSurface(other);
    assert.equal(mock.selectedZSurface, other);
    assert.equal(mock.establishedZSurface, initial);

    mock.selectScenario('setup');
    assert.equal(mock.selectedZSurface, mock.establishedZSurface);

    mock.setZSurface(other);
    mock.setManualZero('z');
    assert.equal(mock.establishedZSurface, other);
    assert.equal(mock.selectedZSurface, other);
    mock.establishedZSurface = initial;
    assert.equal(mock.selectedZSurface, initial);
  } finally {
    mock.selectScenario('empty');
  }
});

test('Manual spindle start requires confirmation, stops immediately, and stays locked in LEVEL 5/6 live mode', async () => {
  mock.selectScenario('setup');
  try {
    assert.equal(mock.spindleRunning, false);
    assert.equal(mock.canToggleManualSpindle, true);

    const cancelled = mock.toggleManualSpindle();
    assert.equal(mock.confirmation.kind, 'spindle');
    assert.equal(mock.confirmation.clearZone, false);
    assert.equal(mock.confirmation.protection, false);
    assert.equal(mock.confirmation.emergencyStop, false);
    assert.equal(mock.confirmationReady, false);
    mock.confirmation.clearZone = true;
    mock.confirmation.protection = true;
    assert.equal(mock.confirmationReady, false);
    mock.finishConfirmation(false);
    await cancelled;
    assert.equal(mock.spindleRunning, false);

    const started = mock.toggleManualSpindle();
    mock.confirmation.clearZone = true;
    mock.confirmation.protection = true;
    mock.confirmation.emergencyStop = true;
    assert.equal(mock.confirmationReady, true);
    mock.finishConfirmation(true);
    await started;
    assert.equal(mock.manualSpindleActive, true);
    assert.equal(mock.spindleRunning, true);
    assert.equal(mock.canStop, true);

    // Manual stop is immediate with no modal.
    await mock.toggleManualSpindle();
    assert.equal(mock.confirmation, null);
    assert.equal(mock.spindleRunning, false);

    // Stop button also shuts down a manually started spindle.
    const startedAgain = mock.toggleManualSpindle();
    mock.confirmation.clearZone = true;
    mock.confirmation.protection = true;
    mock.confirmation.emergencyStop = true;
    mock.finishConfirmation(true);
    await startedAgain;
    assert.equal(mock.spindleRunning, true);
    mock.requestStop();
    assert.equal(mock.spindleRunning, false);

    // Live mode LEVEL 5/6 keeps spindle strictly locked until M15 (LEVEL 7).
    mock.liveMode = true;
    assert.equal(mock.canToggleManualSpindle, false);
    await mock.toggleManualSpindle();
    assert.equal(mock.confirmation, null);
    assert.equal(mock.spindleRunning, false);
  } finally {
    mock.finishConfirmation(false);
    mock.liveMode = false;
    mock.selectScenario('empty');
  }
});

test('M14 recovery blocks bypass on identity refusal and requires physical trust + L6 + consent in live mode', async () => {
  mock.selectScenario('setup');
  try {
    mock.liveMode = true;
    mock.liveDryRunUnlocked = true;
    mock.recoveryChecks = { tool: true, stock: true, rehome: true, clearPath: true };

    // 1. Identity refusal (`M14` scenario 5) strictly blocks guided recovery.
    mock.recoveryPlan = null;
    mock.recoveryRefusalReason = 'empreinte SHA-256 du fichier .sbp modifiée';
    assert.equal(mock.canCompleteGuidedRecovery, false);

    // 2. Valid guided recovery plan still requires full physical trust (XY + X0/Y0 + Z0) in live mode.
    mock.recoveryRefusalReason = null;
    mock.recoveryPlan = {
      strategy: 'guided_recovery',
      failure_class: 'host_usb_disconnect',
      last_confirmed_event: 4,
      resume_from_event_index: 4,
      resume_event_id: 5,
      resume_source_line: 10,
      safety: 'caution',
      overlap_mm: 0,
      skipped_non_replayable_hooks: 2,
      reentry_steps: [],
      required_operator_checks: [],
      warnings: [],
    };
    mock.xyHomed = false;
    assert.equal(mock.canCompleteGuidedRecovery, false);
    mock.xyHomed = true;
    mock.zRefTrusted = false;
    assert.equal(mock.canCompleteGuidedRecovery, false);
    mock.zRefTrusted = true;
    mock.liveDryRunUnlocked = false;
    assert.equal(mock.canCompleteGuidedRecovery, false);
    mock.liveDryRunUnlocked = true;
    assert.equal(mock.canCompleteGuidedRecovery, true);

    // 3. Launching live guided recovery requires the fresh start confirmation (PPE + E-stop + spindle key OFF).
    const launch = mock.completeGuidedRecovery();
    assert.equal(mock.confirmation.kind, 'start');
    assert.equal(mock.confirmation.spindleKeyMode, 'off');
    mock.finishConfirmation(false);
    await launch;
    assert.equal(mock.confirmation, null);

    // 4. Dismissal clears the recovery state cleanly.
    await mock.dismissInterruptedJournal();
    assert.equal(mock.recoveryPlan, null);
    assert.equal(mock.recoveryRefusalReason, null);
  } finally {
    mock.finishConfirmation(false);
    mock.liveMode = false;
    mock.liveDryRunUnlocked = false;
    mock.recoveryPlan = null;
    mock.recoveryRefusalReason = null;
    mock.selectScenario('empty');
  }
});

test('R-029 saved XY origin presets require XY homing and never alter Z0 trust', async () => {
  mock.selectScenario('setup');
  try {
    mock.originOffsetX = 140;
    mock.originOffsetY = 260;
    mock.xyHomed = false;
    await mock.saveWorkOriginPreset('Gabarit test');
    assert.equal(mock.workOriginPresets.length, 0);

    mock.xyHomed = true;
    await mock.saveWorkOriginPreset('Gabarit test');
    assert.equal(mock.workOriginPresets.length, 1);
    const id = mock.workOriginPresets[0].id;

    // Simulate unhomed restart with untrusted X0/Y0/Z0.
    mock.xyHomed = false;
    mock.xOriginTrusted = false;
    mock.yOriginTrusted = false;
    mock.zRefTrusted = false;
    mock.originOffsetX = 0;
    mock.originOffsetY = 0;

    await mock.applyWorkOriginPreset(id);
    assert.equal(mock.xOriginTrusted, false);
    assert.equal(mock.originOffsetX, 0);

    // Home XY -> restore XY succeeds, while Z0 remains strictly untrusted.
    mock.xyHomed = true;
    await mock.applyWorkOriginPreset(id);
    assert.equal(mock.xOriginTrusted, true);
    assert.equal(mock.yOriginTrusted, true);
    assert.equal(mock.originOffsetX, 140);
    assert.equal(mock.originOffsetY, 260);
    assert.equal(mock.zRefTrusted, false);

    await mock.deleteWorkOriginPreset(id);
    assert.equal(mock.workOriginPresets.length, 0);
  } finally {
    mock.workOriginPresets = [];
    mock.selectScenario('empty');
  }
});

test('M15 LEVEL 7 unlocks manual spindle with key-ON confirmation and flips job start key check to ON', async () => {
  mock.selectScenario('setup');
  try {
    mock.liveMode = true;
    mock.liveDryRunUnlocked = true;
    mock.liveSpindleUnlocked = false;
    assert.equal(mock.canToggleManualSpindle, false);

    // Unlock LEVEL 7 -> manual spindle requires clearZone + PPE + E-stop + key ON + valid RPM.
    mock.liveSpindleUnlocked = true;
    assert.equal(mock.canToggleManualSpindle, true);

    const startSpindle = mock.toggleManualSpindle();
    assert.equal(mock.confirmation.kind, 'spindle');
    assert.equal(mock.confirmation.liveLevel7, true);
    assert.equal(mock.confirmation.spindleKey, false);
    mock.confirmation.clearZone = true;
    mock.confirmation.protection = true;
    mock.confirmation.emergencyStop = true;
    assert.equal(mock.confirmationReady, false); // spindleKey still false
    mock.confirmation.spindleKey = true;
    mock.confirmation.rpm = 12000;
    assert.equal(mock.confirmationReady, true);
    mock.finishConfirmation(true);
    await startSpindle;
    assert.equal(mock.spindleRunning, true);
    assert.equal(mock.spindleRpmConfirmed, 12000);

    // Turning spindle OFF is immediate with zero modal.
    await mock.toggleManualSpindle();
    assert.equal(mock.confirmation, null);
    assert.equal(mock.spindleRunning, false);

    // Starting a job in LEVEL 7 requires spindleKeyMode === 'on' AND executionMode === 'live_spindle_l7' (`AUD-007`).
    const startJob = mock.requestStartOrResume();
    assert.equal(mock.confirmation.kind, 'start');
    assert.equal(mock.confirmation.executionMode, 'live_spindle_l7');
    assert.equal(mock.confirmation.spindleKeyMode, 'on');
    mock.finishConfirmation(false);
    await startJob;

    // Guided recovery MUST stay strictly `guided_recovery_l6` + `spindleKeyMode === 'off'` even if L7 is toggled on (`AUD-007`)!
    mock.recoveryPlan = {
      strategy: 'guided_recovery',
      failure_class: 'host_usb_disconnect',
      last_confirmed_event: 5,
      resume_from_event_index: 5,
      resume_event_id: 6,
      resume_source_line: 10,
      reentry_steps: [],
      required_operator_checks: [],
      warnings: [],
    };
    mock.recoveryChecks = { tool: true, stock: true, rehome: true, clearPath: true };
    const recStart = mock.completeGuidedRecovery();
    assert.equal(mock.confirmation.kind, 'start');
    assert.equal(mock.confirmation.executionMode, 'guided_recovery_l6');
    assert.equal(mock.confirmation.spindleKeyMode, 'off');
    mock.finishConfirmation(false);
    await recStart;
  } finally {
    mock.finishConfirmation(false);
    mock.recoveryPlan = null;
    mock.liveMode = false;
    mock.liveDryRunUnlocked = false;
    mock.liveSpindleUnlocked = false;
    mock.liveOut1Active = false;
    mock.selectScenario('empty');
  }
});

test('AUD-003/AUD-008/AUD-009: L7 unlock confirmation, unambiguous active-origin verify requiring Z0, and simulated preset blocked live', async () => {
  mock.selectScenario('setup');
  try {
    // 1. Unlocking L7 requires explicit qualification confirmation (`AUD-003`).
    mock.liveMode = true;
    mock.liveDryRunUnlocked = true;
    mock.liveSpindleUnlocked = false;
    const unlock = mock.setLiveSpindleUnlocked(true);
    assert.equal(mock.confirmation.kind, 'unlock_l7');
    assert.equal(mock.confirmationReady, false);
    mock.confirmation.m14Validated = true;
    mock.confirmation.noCutter = true;
    mock.confirmation.supervision = true;
    mock.confirmation.emergencyStop = true;
    assert.equal(mock.confirmationReady, true);
    mock.finishConfirmation(true);
    await unlock;
    assert.equal(mock.liveSpindleUnlocked, true);

    // Re-locking L7 is immediate without modal.
    await mock.setLiveSpindleUnlocked(false);
    assert.equal(mock.confirmation, null);
    assert.equal(mock.liveSpindleUnlocked, false);

    // 2. Active-origin verification requires Z0 trusted and targets strictly the active restored origin (`AUD-008`).
    mock.liveMode = false;
    mock.xyHomed = true;
    mock.xOriginTrusted = true;
    mock.yOriginTrusted = true;
    mock.originOffsetX = 110;
    mock.originOffsetY = 220;
    await mock.saveWorkOriginPreset('Repere A');
    mock.originOffsetX = 330;
    mock.originOffsetY = 440;
    await mock.saveWorkOriginPreset('Repere B');
    const idA = mock.workOriginPresets.find((p) => p.name === 'Repere A').id;

    // Restoring A changes active origin WITHOUT moving the machine, and invalid Z0 blocks SafeZ verification!
    mock.workX = 50;
    mock.workY = 60;
    mock.zRefTrusted = false;
    await mock.applyWorkOriginPreset(idA);
    assert.equal(mock.originOffsetX, 110);
    assert.equal(mock.originOffsetY, 220);
    assert.equal(mock.canVerifyActiveOrigin, false);
    mock.verifyActiveOriginAtSafeZ();
    assert.notEqual(mock.workX, 0);

    // Once Z0 is trusted, verifyActiveOriginAtSafeZ moves strictly to active origin (0, 0) in work coords.
    mock.zRefTrusted = true;
    assert.equal(mock.canVerifyActiveOrigin, true);
    mock.verifyActiveOriginAtSafeZ();
    assert.equal(mock.workX, 0);
    assert.equal(mock.workY, 0);
    assert.equal(mock.machineX, 110);
    assert.equal(mock.machineY, 220);

    // 3. Simulated preset MUST NOT be restored onto a live machine (`AUD-009`).
    mock.liveMode = true;
    mock.originOffsetX = 0;
    mock.originOffsetY = 0;
    await mock.applyWorkOriginPreset(idA);
    assert.equal(mock.originOffsetX, 0);
    assert.equal(mock.originOffsetY, 0);

    // 4. Action 7: controllerConnected reflects controller_state.connection even while live_mode is true.
    mock.syncFromDaemon(
      {
        live_mode: true,
        live_dry_run_unlocked: true,
        live_spindle_unlocked: true,
        controller_state: { connection: 'ConnectedActive', reported_inputs: {}, reported_outputs: {} },
        machine_state: { homed_axes: { X: 'Trusted', Y: 'Trusted' }, xy_work_origin_trust: 'Trusted', z_reference_trust: 'Trusted' },
        resolved_requirements: mock.resolvedRequirements,
        workflow: mock.workflow,
        execution_state: { lifecycle: 'Idle' },
      },
      null,
    );
    assert.equal(mock.controllerConnected, true);
    mock.syncFromDaemon(
      {
        live_mode: true,
        live_dry_run_unlocked: true,
        live_spindle_unlocked: true,
        controller_state: { connection: 'Faulted', reported_inputs: {}, reported_outputs: {} },
        machine_state: { homed_axes: {}, xy_work_origin_trust: 'Unknown', z_reference_trust: 'Unknown' },
        resolved_requirements: mock.resolvedRequirements,
        workflow: mock.workflow,
        execution_state: { lifecycle: 'Faulted' },
      },
      null,
    );
    assert.equal(mock.controllerConnected, false);

    // 5. Actions 8 & 9: same-name live & sim presets coexist, and legacy / cross-profile preset requires explicit confirmation!
    mock.liveMode = false;
    mock.situation = 'ready';
    mock.xyHomed = true;
    mock.xOriginTrusted = true;
    mock.yOriginTrusted = true;
    mock.workOriginPresets = [
      {
        id: 'legacy-ancien',
        name: 'Ancien',
        source_file: null,
        machine_x_mm: 55,
        machine_y_mm: 66,
        preferred_z_surface: null,
        saved_at_epoch_ms: 1,
        note: null,
        provenance: 'legacy_unverified',
        profile_id: null,
        profile_revision: null,
      },
    ];
    mock.originOffsetX = 0;
    mock.originOffsetY = 0;
    const applyLegacy = mock.applyWorkOriginPreset('legacy-ancien');
    assert.equal(mock.confirmation.kind, 'apply_preset');
    assert.equal(mock.confirmation.isLegacy, true);
    assert.equal(mock.confirmationReady, false);
    mock.confirmation.confirmed = true;
    assert.equal(mock.confirmationReady, true);
    mock.finishConfirmation(true);
    await applyLegacy;
    assert.equal(mock.originOffsetX, 55);
    assert.equal(mock.originOffsetY, 66);

    // 6. Points 4 & 5: disconnected unconfirmed_unknown survives syncFromDaemon, and saving
    //    simulated "Gabarit" never overwrites a legacy real preset with id "sim-gabarit".
    mock.syncFromDaemon(
      {
        live_mode: false,
        live_outputs_disarm_state: 'unconfirmed_unknown',
        live_last_error: 'Déconnexion : COUPURE SORTIES NON CONFIRMÉE',
        controller_state: { connection: 'Disconnected', reported_inputs: {}, reported_outputs: {} },
        machine_state: { homed_axes: {}, xy_work_origin_trust: 'Unknown', z_reference_trust: 'Unknown' },
        resolved_requirements: mock.resolvedRequirements,
        workflow: mock.workflow,
        execution_state: { lifecycle: 'Idle' },
      },
      null,
    );
    assert.equal(mock.liveMode, false);
    assert.equal(mock.liveOutputsDisarmState, 'unconfirmed_unknown');

    mock.liveOutputsDisarmState = 'confirmed_off';
    mock.xyHomed = true;
    mock.xOriginTrusted = true;
    mock.yOriginTrusted = true;
    mock.originOffsetX = 333;
    mock.originOffsetY = 444;
    mock.workOriginPresets = [
      {
        id: 'sim-gabarit',
        name: 'Sim Gabarit',
        source_file: null,
        machine_x_mm: 111,
        machine_y_mm: 222,
        preferred_z_surface: null,
        saved_at_epoch_ms: 1,
        note: null,
        provenance: 'legacy_unverified',
        profile_id: null,
        profile_revision: null,
      },
    ];
    await mock.saveWorkOriginPreset('Gabarit');
    assert.equal(mock.workOriginPresets.length, 2);
    assert.ok(mock.workOriginPresets.some((p) => p.id === 'sim-gabarit' && p.machine_x_mm === 111));
    assert.ok(mock.workOriginPresets.some((p) => p.id === 'sim::gabarit' && p.machine_x_mm === 333));
  } finally {
    mock.finishConfirmation(false);
    mock.liveMode = false;
    mock.liveDryRunUnlocked = false;
    mock.liveSpindleUnlocked = false;
    mock.liveOutputsDisarmState = 'confirmed_off';
    mock.workOriginPresets = [];
    mock.selectScenario('empty');
  }
});
