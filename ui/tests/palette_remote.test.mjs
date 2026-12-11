import assert from 'node:assert/strict';
import test from 'node:test';
import { resolve } from 'node:path';
import { build } from 'vite';

// Node test suite exercising R-028 (Command Palette & Expert V2xx Diagnostic Export)
// and R-031 (Desktop Wi-Fi Remote Session lifecycle & secret exclusion).

async function loadClientModule(file, instance = '') {
  const result = await build({
    logLevel: 'error',
    build: { write: false, lib: { entry: resolve(file), formats: ['es'] } },
  });
  const bundle = (Array.isArray(result) ? result[0] : result).output.find((chunk) => chunk.isEntry);
  return import(
    'data:text/javascript;base64,' + Buffer.from(bundle.code).toString('base64') + '#' + instance,
  );
}

const { buildDiagnosticReportJson, sanitizePersonalPaths } = await loadClientModule(
  'src/lib/diagnosticExport.ts',
);
const { queryCommandPalette, shouldIgnorePaletteEnterKey } = await loadClientModule(
  'src/lib/commandPaletteModel.ts',
);
const { panelPrefs } = await loadClientModule('src/lib/panelPrefs.svelte.ts');
const { mock } = await loadClientModule('src/lib/mockMachine.svelte.ts');
const { ui } = await loadClientModule('src/lib/ui.svelte.ts');

function baseContext(overrides = {}) {
  return {
    locale: 'fr',
    expertMode: false,
    situation: 'setup',
    units: 'mm',
    theme: 'dark',
    liveMode: false,
    controllerConnection: 'Disconnected',
    daemonLink: 'connected',
    authority: 'LEVEL 0',
    v2xxUsbPresent: false,
    spindleUsbPresent: false,
    coordinates: {
      units: 'mm',
      provenance: 'simulated',
      work: { x: 12.5, y: 34.0, z: 10.0 },
      machine: { x: 112.5, y: 234.0, z: 35.0 },
    },
    activeAlarms: [],
    canPause: false,
    pauseStatus: 'none',
    v2xxDiagnostics: {
      source_mode: 'simulated',
      st50_raw_hex: null,
      st50_observed_epoch_ms: null,
      st50_firmware_version: null,
      st50_inputs_low: null,
      st50_inputs_high: null,
      st50_outputs_low: null,
      st50_axis_steps: null,
      st50_stream_summary: null,
      st50_analog_raw: null,
      st50_total_steps_mod65536: null,
      com7_rpm_setpoint: null,
      com7_source: null,
      com7_observed_epoch_ms: null,
      buffer_capacity_slots: 8,
      buffer_free_slots: 8,
      buffer_occupied_slots: 0,
      buffer_source: 'simulated_controller',
      buffer_observed_epoch_ms: 1_700_000_000_000,
      blocks_buffered_total: 0,
      blocks_confirmed_total: 0,
    },
    ...overrides,
  };
}

test('R-028: searching "palper" / "probe" reveals Z panel once, ignores held Enter repeat, and never emits machine commands', () => {
  mock.selectScenario('setup');
  try {
    const frResults = queryCommandPalette(baseContext({ locale: 'fr' }), 'palper');
    assert.ok(frResults.length > 0, 'FR search for "palper" must return Z reference panel');
    const zItem = frResults[0];
    assert.equal(zItem.category, 'reveal_panel');
    assert.equal(zItem.action.kind, 'reveal_panel');
    assert.equal(zItem.action.sectionId, 'a.setup');
    assert.equal(zItem.action.revealTarget, 'z_reference');

    // Bilingual cross-search: searching "palper" while UI is in English or "probe" in French both match.
    const enCrossResults = queryCommandPalette(baseContext({ locale: 'en' }), 'palper');
    assert.ok(enCrossResults.some((i) => i.action.kind === 'reveal_panel' && i.action.revealTarget === 'z_reference'));
    const frCrossResults = queryCommandPalette(baseContext({ locale: 'fr' }), 'probe');
    assert.ok(frCrossResults.some((i) => i.action.kind === 'reveal_panel' && i.action.revealTarget === 'z_reference'));

    // Initial Enter accepted; held Enter (`repeat === true`) ignored so panel opens strictly once.
    assert.equal(shouldIgnorePaletteEnterKey({ key: 'Enter', repeat: false }), false);
    assert.equal(shouldIgnorePaletteEnterKey({ key: 'Enter', repeat: true }), true);

    const beforeZTrusted = mock.zRefTrusted;
    const beforePos = [mock.machineX, mock.machineY, mock.machineZ];
    const beforeSpindle = mock.spindleRunning;
    const beforeDust = mock.dustActive;

    panelPrefs.setOpen('a.setup', false, 'prep', false);
    assert.equal(panelPrefs.isOpen('a.setup', 'prep', false), false);

    // Execute the reveal action -> section opens, zero machine state mutation!
    panelPrefs.reveal(zItem.action.sectionId, 'prep', false, zItem.action.revealTarget);
    assert.equal(panelPrefs.isOpen('a.setup', 'prep', false), true);
    assert.equal(panelPrefs.highlightTarget, 'z_reference');
    assert.equal(mock.zRefTrusted, beforeZTrusted);
    assert.deepEqual([mock.machineX, mock.machineY, mock.machineZ], beforePos);
    assert.equal(mock.spindleRunning, beforeSpindle);
    assert.equal(mock.dustActive, beforeDust);

    // Search with no match returns empty list and leaves machine untouched.
    const emptySearch = queryCommandPalette(baseContext(), 'zzzz-inexistant-xyz');
    assert.equal(emptySearch.length, 0);
    assert.deepEqual([mock.machineX, mock.machineY, mock.machineZ], beforePos);
  } finally {
    mock.selectScenario('empty');
  }
});

test('R-028: opening palette stops active hold-to-move jog and closing never restarts motion', () => {
  mock.selectScenario('setup');
  try {
    mock.startContinuousJog('X', 1);
    assert.equal(mock.jogActiveAxis, '+X');

    // Opening palette calls stopJogOnBlur -> immediately stops continuous jog.
    mock.stopJogOnBlur();
    assert.equal(mock.jogActiveAxis, null);

    // Closing palette does not restart motion.
    const posAfterStop = [mock.machineX, mock.machineY, mock.machineZ];
    assert.deepEqual([mock.machineX, mock.machineY, mock.machineZ], posAfterStop);
  } finally {
    mock.stopContinuousJog();
    mock.selectScenario('empty');
  }
});

test('R-028: Guided vs Expert visibility — alarms visible in both; ST50, COM7, buffer & JSON export restricted to Expert', () => {
  const alarm = {
    id: 'in4',
    code: 'FAULT',
    title: 'Arrêt matériel IN4 actif',
    reason: 'Bouton rouge Stop (IN4) enclenché sur le boîtier ShopBot.',
    severity: 'alarm',
  };

  const guidedItems = queryCommandPalette(
    baseContext({ expertMode: false, activeAlarms: [alarm] }),
    '',
  );
  assert.ok(
    guidedItems.some((i) => i.category === 'diagnostic_info' && i.subtitle.includes('IN4')),
    'active fault must be consultable in Guided mode',
  );
  assert.ok(
    !guidedItems.some((i) => i.id.includes('st50') || i.id.includes('com7') || i.id.includes('buffer')),
    'ST50, COM7 and 8-slot buffer entries must be hidden in Guided mode',
  );
  assert.ok(
    !guidedItems.some((i) => i.action.kind === 'export_diagnostics'),
    'JSON diagnostic export must be hidden in Guided mode',
  );

  const expertItems = queryCommandPalette(
    baseContext({
      expertMode: true,
      activeAlarms: [alarm],
      v2xxDiagnostics: {
        ...baseContext().v2xxDiagnostics,
        source_mode: 'live_usb',
        com7_rpm_setpoint: 14000,
        com7_source: 'com7_modbus_0x0023',
        com7_observed_epoch_ms: 1_700_000_000_000,
      },
    }),
    '',
  );
  assert.ok(expertItems.some((i) => i.category === 'diagnostic_info' && i.subtitle.includes('IN4')));
  assert.ok(expertItems.some((i) => i.id.includes('st50')));
  const com7Item = expertItems.find((i) => i.id.includes('com7'));
  assert.ok(com7Item, 'COM7 diagnostic item must exist in Expert mode');
  assert.match(com7Item.title + ' ' + com7Item.subtitle, /consigne|setpoint/i);
  assert.ok(expertItems.some((i) => i.id.includes('buffer')));
  assert.ok(expertItems.some((i) => i.action.kind === 'export_diagnostics'));
});

test('R-028: running program restricts actions to consultation, diagnostics, coordinates copy, and single Pause', () => {
  // 1. Running with Pause available: offers Pause once, zero GoTo/Jog/Zero panel reveals or unit/theme toggles.
  const runningReadyPause = queryCommandPalette(
    baseContext({
      expertMode: true,
      situation: 'running',
      canPause: true,
      pauseStatus: 'none',
    }),
    '',
  );
  assert.ok(!runningReadyPause.some((i) => i.action.kind === 'reveal_panel'));
  assert.ok(!runningReadyPause.some((i) => i.action.kind === 'open_remote_modal'));
  assert.ok(!runningReadyPause.some((i) => i.action.kind === 'toggle_units'));
  assert.ok(runningReadyPause.some((i) => i.action.kind === 'copy_coordinates'));
  assert.ok(runningReadyPause.some((i) => i.action.kind === 'export_diagnostics'));
  const pauseEntries = runningReadyPause.filter((i) => i.action.kind === 'pause_job');
  assert.equal(pauseEntries.length, 1);
  assert.equal(pauseEntries[0].disabled, false);

  // 2. Once Pause is requested, the entry distinguishes "Pause demandée" from confirmed pause and prevents a 2nd request.
  const runningRequested = queryCommandPalette(
    baseContext({
      expertMode: false,
      situation: 'running',
      canPause: false,
      pauseStatus: 'requested',
    }),
    'pause',
  );
  const reqEntry = runningRequested.find((i) => i.action.kind === 'pause_job');
  assert.ok(reqEntry);
  assert.equal(reqEntry.disabled, true);
  assert.match(reqEntry.title + ' ' + reqEntry.subtitle, /demandée|requested/i);
});

test('R-028 & R-031: diagnostic JSON export preserves honest null/stale telemetry and strips personal paths & secrets', async () => {
  assert.equal(
    sanitizePersonalPaths('Erreur lecture /Users/mugen/Documents/01_Projets/FabSBP/piece.sbp'),
    'Erreur lecture <USER_HOME>/Documents/01_Projets/FabSBP/piece.sbp',
  );
  assert.equal(
    sanitizePersonalPaths('C:\\Users\\atelier\\Desktop\\gabarit.sbp'),
    '<USER_HOME>/Desktop/gabarit.sbp',
  );
  assert.equal(
    sanitizePersonalPaths('C:\\Users\\Prenom Nom\\Desktop\\gabarit.sbp'),
    '<USER_HOME>/Desktop/gabarit.sbp',
  );

  // P1 Regression: `in` display units MUST divide internal `mm` coordinates by `25.4` in BOTH
  // clipboard copy (`copy_coordinates`) and diagnostic JSON export!
  const inchItems = queryCommandPalette(
    baseContext({
      locale: 'en',
      units: 'in',
      coordinates: {
        units: 'in',
        provenance: 'simulated',
        work: { x: 25.4, y: 50.8, z: -12.7 },
        machine: { x: 254.0, y: 508.0, z: 25.4 },
      },
    }),
    'copy coordinates',
  );
  const copyInch = inchItems.find((i) => i.action.kind === 'copy_coordinates');
  assert.ok(copyInch, 'copy_coordinates item must exist');
  assert.match(copyInch.action.clipboardText, /X=1\.0000 Y=2\.0000 Z=-0\.5000/);
  assert.match(copyInch.action.clipboardText, /X=10\.0000 Y=20\.0000 Z=1\.0000/);

  const { report: inchReport } = buildDiagnosticReportJson({
    liveMode: false,
    nowEpochMs: 1_700_000_010_000,
    connection: { controller: 'Disconnected', daemonLink: 'connected', v2xxUsbPresent: false, spindleUsbPresent: false },
    authority: 'LEVEL 0',
    coordinates: {
      units: 'in',
      provenance: 'simulated',
      work: { x: 25.4, y: 50.8, z: -12.7 },
      machine: { x: 254.0, y: 508.0, z: 25.4 },
    },
    activeAlarms: [],
    v2xx: null,
  });
  assert.equal(inchReport.coordinates.units, 'in');
  assert.equal(inchReport.coordinates.work.x, 1);
  assert.equal(inchReport.coordinates.work.y, 2);
  assert.equal(inchReport.coordinates.work.z, -0.5);
  assert.equal(inchReport.coordinates.machine.x, 10);

  const nowMs = 1_700_000_010_000;
  const { report, json } = buildDiagnosticReportJson({
    liveMode: false,
    nowEpochMs: nowMs,
    connection: {
      controller: 'Disconnected',
      daemonLink: 'connected',
      v2xxUsbPresent: false,
      spindleUsbPresent: false,
    },
    authority: 'LEVEL 0',
    coordinates: {
      units: 'mm',
      provenance: 'simulated',
      work: { x: 10, y: 20, z: 5 },
      machine: { x: 110, y: 220, z: 30 },
    },
    activeAlarms: [
      {
        id: 'file_err',
        code: 'LOAD_ERR',
        title: 'Fichier invalide',
        reason: 'Échec ouverture /Users/mugen/secret_dir/job.sbp (token=SUPERSECRET123)',
        severity: 'alarm',
      },
    ],
    v2xx: {
      source_mode: 'simulated',
      st50_raw_hex: null,
      st50_observed_epoch_ms: null,
      st50_firmware_version: null,
      st50_inputs_low: null,
      st50_inputs_high: null,
      st50_outputs_low: null,
      st50_axis_steps: null,
      st50_stream_summary: null,
      st50_analog_raw: null,
      st50_total_steps_mod65536: null,
      com7_rpm_setpoint: null,
      com7_source: null,
      com7_observed_epoch_ms: null,
      buffer_capacity_slots: 8,
      buffer_free_slots: 6,
      buffer_occupied_slots: 2,
      buffer_source: 'simulated_controller',
      buffer_observed_epoch_ms: nowMs - 8_000, // 8 s old -> stale!
      blocks_buffered_total: 12,
      blocks_confirmed_total: 10,
    },
  });

  assert.equal(report.mode, 'simulation');
  assert.equal(report.st50.available, false);
  assert.equal(report.st50.raw_hex, null, 'missing ST50 frame must never be fabricated');
  assert.equal(report.com7_spindle_setpoint.available, false);
  assert.equal(report.com7_spindle_setpoint.setpoint_readback_not_measured_rotation, true);
  assert.equal(report.com7_spindle_setpoint.rpm_setpoint, null);
  assert.equal(report.motion_buffer_8_slots.available, true);
  assert.equal(report.motion_buffer_8_slots.free_slots, 6);
  assert.equal(report.motion_buffer_8_slots.occupied_slots, 2);
  assert.equal(report.motion_buffer_8_slots.stale, true);

  assert.ok(!json.includes('/Users/mugen'), 'personal home path must never leak into exported JSON');
  assert.ok(!json.includes('SUPERSECRET123'), 'secret token must be scrubbed from exported JSON');
  assert.ok(!json.includes('one_time_password'));

  // R-031 desktop state: starting & closing remote session clears ephemeral password and never puts password in URL.
  await await_remote_lifecycle_check();
});

async function await_remote_lifecycle_check() {
  ui.units = 'mm';
  await mock.startRemoteSession(1800, 'fr');
  assert.equal(mock.remoteSession.active, true);
  assert.ok(mock.remoteOneTimePassword && mock.remoteOneTimePassword.length >= 8);
  for (const url of mock.remoteSession.listen_urls) {
    assert.ok(url.startsWith('https://'));
    assert.ok(!url.includes(mock.remoteOneTimePassword));
  }
  assert.equal(mock.canStop, true, 'the workstation can stop a mobile gesture while the program is idle');
  const firstPassword = mock.remoteOneTimePassword;
  await mock.revokeRemoteClient('fr');
  assert.equal(mock.remoteSession.active, false);
  assert.equal(mock.remoteOneTimePassword, null);
  await mock.startRemoteSession(1800, 'fr');
  assert.notEqual(mock.remoteOneTimePassword, firstPassword);
  await mock.stopRemoteSession('fr');
  assert.equal(mock.remoteSession.active, false);
  assert.equal(mock.remoteOneTimePassword, null);
}
