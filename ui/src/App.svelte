<script lang="ts">
  // Maquette interactive complète FabSBP — M7B (R-027) en Variante A (retenue) :
  // Cockpit Atelier 3 colonnes (Fab Design System + controller-ux-ui),
  // plateau réel X = 600 mm × Y = 1200 mm, 7 scénarios simulés hors machine,
  // envoi à des coordonnées précises, X0/Y0/Z0 manuels avec choix Brut vs Plateau,
  // commande manuelle aspiration (OUT5–OUT12) et 4 schémas techniques vectoriels.
  import AppBar from './components/AppBar.svelte';
  import StatusBar from './components/StatusBar.svelte';
  import Section from './components/Section.svelte';
  import Alerts from './components/Alerts.svelte';
  import Dialog from './components/Dialog.svelte';
  import MotionConfirmation from './components/MotionConfirmation.svelte';
  import CommandPalette from './components/CommandPalette.svelte';
  import RemoteControlModal from './components/RemoteControlModal.svelte';
  import SafetyCluster from './components/SafetyCluster.svelte';
  import CoordinatesReadout from './components/CoordinatesReadout.svelte';
  import TrustStrip from './components/TrustStrip.svelte';
  import JogPad from './components/JogPad.svelte';
  import GoToCoordinates from './components/GoToCoordinates.svelte';
  import ManualZeroPanel from './components/ManualZeroPanel.svelte';
  import WorkspaceScenarios from './components/WorkspaceScenarios.svelte';
  import TechnicalDiagram, { type DiagramKind } from './components/TechnicalDiagram.svelte';
  import { onMount } from 'svelte';
  import { BookOpen, FlaskConical, FolderOpen, RotateCcw, ShieldAlert, ZapOff } from '@lucide/svelte';
  import { ui } from './lib/ui.svelte';
  import { theme } from './lib/theme.svelte';
  import { i18n, t } from './lib/i18n.svelte';
  import { tip } from './lib/tip';
  import { mock, type ScenarioId } from './lib/mockMachine.svelte';
  import { panelPrefs } from './lib/panelPrefs.svelte';
  import { daemon } from './lib/daemonClient.svelte';

  const scenarios: ScenarioId[] = ['empty', 'profile', 'setup', 'running', 'paused', 'recovery', 'alarm'];
  const diagramKinds: DiagramKind[] = ['axes', 'xy_origin', 'z_reference', 'z_plate'];

  let openDiagram = $state<DiagramKind | null>(null);
  let paletteOpen = $state(false);
  let remoteModalOpen = $state(false);

  function openCommandPalette() {
    // Une confirmation opérateur ou une fenêtre modale `<dialog>` déjà ouverte garde la priorité (`R-028`).
    if (mock.confirmation || remoteModalOpen || openDiagram !== null || ui.help) return;
    paletteOpen = true;
  }

  const remoteSessionId = $derived(mock.remoteSession.active ? mock.remoteSession.started_at_epoch_ms : null);
  let preferenceSync = Promise.resolve();
  $effect(() => {
    const sessionId = remoteSessionId;
    const locale = i18n.locale;
    const units = ui.units;
    if (sessionId === null) return;
    preferenceSync = preferenceSync.then(async () => {
      if (remoteSessionId !== sessionId || i18n.locale !== locale || ui.units !== units) return;
      if (mock.remoteSession.locale === locale && mock.remoteSession.display_units === units) return;
      if (daemon.isTauri) await daemon.updateRemotePreferences(locale, units);
      else mock.remoteSession = { ...mock.remoteSession, locale, display_units: units };
    }).catch((err) => ui.toast(String(err)));
  });

  const palettePauseStatus = $derived<'none' | 'requested' | 'confirmed'>(
    mock.pauseStatus === 'requested'
      ? 'requested'
      : mock.situation === 'paused' || mock.pauseStatus === 'confirmed'
        ? 'confirmed'
        : 'none',
  );

  const paletteAlarms = $derived.by(() => {
    const out: { id?: string; code?: string | null; title: string; reason: string; severity?: string }[] = [];
    if (mock.hasActiveAlarm) {
      out.push({
        id: 'alarm',
        code: 'FAULT',
        title: i18n.locale === 'fr' ? 'Alarme machine active' : 'Active machine alarm',
        reason: mock.activeAlarmMessage ?? t('panels.alarmMsg'),
        severity: 'alarm',
      });
    }
    if (mock.liveOutputsDisarmState === 'unconfirmed_unknown') {
      out.push({
        id: 'outputs_unconfirmed',
        code: 'OUTPUTS_UNCONFIRMED',
        title: t('trust.spindleUnconfirmed'),
        reason: t('trust.spindleLiveUnconfirmedTip'),
        severity: 'alarm',
      });
    }
    for (const issue of mock.blockingIssues) {
      if (issue.id === 'alarm') continue;
      out.push({
        id: issue.id,
        code: `BLOCK_${issue.id.toUpperCase()}`,
        title: issue.shortLabel,
        reason: issue.fullExplanation,
        severity: 'blocked',
      });
    }
    return out;
  });

  onMount(() => daemon.startPolling((snap, prev) => mock.syncFromDaemon(snap, prev)));

  const controllerConnected = $derived(mock.controllerConnected);

  const connectionStatusLabel = $derived(
    controllerConnected ? t('status.controllerConnected') : t('status.controllerOffline'),
  );

  const operatingModeLabel = $derived.by(() => {
    if (mock.liveMode) {
      if (mock.liveSpindleUnlocked) return t('status.modeSpindleL7');
      return mock.liveDryRunUnlocked ? t('status.modeDryRun') : t('status.modeLive');
    }
    return t('status.modeSimulation');
  });

  const readinessState = $derived.by<'ready' | 'warning' | 'failed' | 'loading'>(() => {
    if (mock.hasActiveAlarm) return 'failed';
    if (mock.pauseStatus === 'requested' || mock.situation === 'paused') return 'warning';
    if (mock.situation === 'running') return 'ready';
    if (mock.canStart && mock.situation === 'ready') return 'ready';
    if (mock.loadedJob !== null) return 'warning';
    return 'loading';
  });

  const readinessLabel = $derived.by(() => {
    if (mock.hasActiveAlarm) return t('status.alarm');
    if (mock.pauseStatus === 'requested') return t('status.pauseRequested');
    if (mock.situation === 'running') return t('status.running');
    if (mock.situation === 'paused') return t('status.paused');
    if (mock.canStart && mock.situation === 'ready') return t('status.readyToStart');
    if (mock.loadedJob !== null) return t('status.startBlocked');
    return t('status.waitingFile');
  });

  const activeAlerts = $derived.by(() => {
    const list: { code: string; severity: 'error' | 'warning' | 'info'; message: string }[] = [];
    // Priorité absolue à une alarme active (`R-039`).
    if (mock.hasActiveAlarm) {
      list.push({
        code: 'FAULT',
        severity: 'error',
        message: mock.activeAlarmMessage ?? t('panels.alarmMsg'),
      });
    }
    if (mock.liveOutputsDisarmState === 'unconfirmed_unknown') {
      list.push({
        code: 'OUTPUTS_UNCONFIRMED',
        severity: 'error',
        message: t('trust.spindleLiveUnconfirmedTip'),
      });
    } else if (mock.liveMode && mock.liveOutputsDisarmState === 'disarming') {
      list.push({
        code: 'OUTPUTS_DISARMING',
        severity: 'warning',
        message: t('trust.spindleDisarming'),
      });
    }
    if (mock.situation === 'paused' && mock.scenario !== 'recovery') {
      if (mock.pauseStatus === 'requested') {
        list.push({
          code: 'PAUSE_REQUESTED',
          severity: 'warning',
          message: t('panels.pauseRequestedMsg'),
        });
      } else {
        const pct = mock.formatKnownProgress();
        list.push({
          code: 'HOLD_CONFIRMED',
          severity: 'warning',
          message: pct ? t('panels.pausedMsgAt', { pct }) : t('panels.pausedMsg'),
        });
      }
    }
    // En mode Expert (où le guidage n'est pas affiché), conserver le détail des blocages dans le journal.
    if (mock.expertMode) {
      for (const issue of mock.blockingIssues) {
        if (issue.id === 'alarm') continue;
        list.push({ code: `BLOCK_${issue.id}`, severity: 'error', message: issue.fullExplanation });
      }
    }
    if (list.length === 0) {
      list.push({ code: 'PLAN_READY', severity: 'info', message: t('panels.readyMsg') });
    }
    return list;
  });

  function onKeydown(e: KeyboardEvent) {
    // Raccourci global ⌘K (macOS) / Ctrl+K (autres plateformes) (`R-028`).
    if ((e.metaKey || e.ctrlKey) && !e.altKey && !e.shiftKey && e.key.toLowerCase() === 'k') {
      if (mock.confirmation || remoteModalOpen || openDiagram !== null || ui.help) {
        return;
      }
      e.preventDefault();
      if (paletteOpen) {
        paletteOpen = false;
      } else {
        openCommandPalette();
      }
      return;
    }

    const el = e.target as HTMLElement | null;
    if (
      mock.confirmation ||
      paletteOpen ||
      remoteModalOpen ||
      ui.help ||
      openDiagram !== null ||
      (el && (el.tagName === 'INPUT' || el.tagName === 'TEXTAREA' || el.tagName === 'SELECT' || el.isContentEditable))
    ) {
      return;
    }
    if (e.key === '?') {
      ui.help = true;
      return;
    }
    if (e.code === 'Space' && mock.canPause) {
      e.preventDefault();
      mock.requestPause();
      return;
    }
    if (e.key.toLowerCase() === 'd' && !e.metaKey && !e.ctrlKey && !e.altKey) {
      openDiagram = 'z_reference';
    }
  }
</script>

<svelte:window
  onkeydown={onKeydown}
  onblur={() => {
    mock.stopJogOnBlur();
    void daemon.notifyWindowBlur();
  }}
/>

<div class="app">
  <AppBar
    onOpenPalette={openCommandPalette}
    onOpenRemote={() => {
      mock.stopJogOnBlur();
      remoteModalOpen = true;
    }}
  />

  <!-- Barre d'outils d'atelier (scénarios masqués en mode machine réelle) -->
  <div class="sim-bar">
    {#if mock.liveOutputsDisarmState === 'unconfirmed_unknown'}
      <span class="sim-badge live level7">
        ALERTE SORTIES · Coupure OUT=0x00 non confirmée par ST50 !
      </span>
    {:else if mock.liveMode}
      <span
        class="sim-badge live"
        class:level6={mock.liveDryRunUnlocked && !mock.liveSpindleUnlocked}
        class:level7={mock.liveSpindleUnlocked}
      >
        {#if mock.liveSpindleUnlocked}
          LEVEL 7 · Broche & Sorties (M15 · {mock.spindleRunning
            ? `OUT1=1${mock.spindleRpmConfirmed ? ` · COM7 ${mock.spindleRpmConfirmed} tr/min` : ''} · rotation non mesurée`
            : 'OUT1=0 · arrêt non mesuré'})
        {:else if mock.liveDryRunUnlocked}
          {t('status.modeDryRun')} · ShopBot V2xx (LEVEL 6 · OUT = 0x00{mock.liveInhibitedOutputs > 0
            ? ` · ${mock.liveInhibitedOutputs} sortie(s) inhibée(s)`
            : ''})
        {:else}
          {t('status.modeLive')} · ShopBot V2xx (LEVEL 5)
        {/if}
      </span>
    {:else}
      <span class="sim-badge" use:tip={t('mockup.compareTip')}>
        <FlaskConical size={12} />
        {t('status.modeSimulation')}
      </span>
    {/if}

    {#if !mock.liveMode}
      <div class="sim-group" role="radiogroup" aria-label={t('mockup.scenarioLabel')}>
        {#each scenarios as sc (sc)}
          <button
            type="button"
            role="radio"
            aria-checked={mock.scenario === sc}
            class:on={mock.scenario === sc}
            disabled={sc === 'profile' && !mock.expertMode}
            use:tip={sc === 'profile' && !mock.expertMode ? 'Profil machine réservé au mode Expert' : ''}
            onclick={() => mock.selectScenario(sc)}
          >
            {t(`mockup.scenarios.${sc}`)}
          </button>
        {/each}
      </div>
    {/if}

    <div class="right-tools">
      <button
        class="btn primary sm"
        type="button"
        disabled={mock.situation === 'running' || mock.situation === 'paused'}
        use:tip={mock.situation === 'running' || mock.situation === 'paused'
          ? 'Fichier verrouillé pendant l’exécution ou la pause — arrêtez le job pour changer de fichier'
          : 'Ouvrir un fichier .sbp depuis le disque'}
        onclick={() => void mock.openNativeSbpFile()}
      >
        <FolderOpen size={12} />
        Ouvrir .sbp…
      </button>

      <button class="btn sm" type="button" onclick={() => (openDiagram = 'z_reference')}>
        <BookOpen size={12} />
        {t('mockup.diagramsBtn')}
      </button>

      {#if !daemon.isTauri}
        <div class="sim-group" role="radiogroup" aria-label={t('mockup.telemetryLabel')}>
          <button
            type="button"
            role="radio"
            aria-checked={mock.telemetryMode === 'estimated'}
            class:on={mock.telemetryMode === 'estimated'}
            onclick={() => (mock.telemetryMode = 'estimated')}
          >
            {t('mockup.telemetryEstimated')}
          </button>
          <button
            type="button"
            role="radio"
            aria-checked={mock.telemetryMode === 'measured'}
            class:on={mock.telemetryMode === 'measured'}
            onclick={() => (mock.telemetryMode = 'measured')}
          >
            {t('mockup.telemetryMeasured')}
          </button>
        </div>
      {/if}
    </div>
  </div>

  <!-- VARIANTE A RETENUE : Cockpit Atelier 3 colonnes -->
  <div class="main">
    <aside class="panel left">
      {#if mock.loadedJob}
        <Section
          id="a.prog"
          title={t('panels.secProgram')}
          step={1}
          phase={mock.cockpitPhase}
          expertMode={mock.expertMode}
        >
          <dl class="kv">
            <dt>{t('panels.programFile')}</dt>
            <dd>{mock.loadedJob.name}</dd>
            <dt>{t('panels.programSurface')}</dt>
            <dd class="accent">
              {mock.loadedJob.declaredZSurface === 'spoilboard'
                ? t('zero.surfaceSpoilboard')
                : t('zero.surfaceStock')}
            </dd>
            <dt>{t('panels.programSafeZ')}</dt>
            <dd class="tabular">{mock.loadedJob.safeZMm.toFixed(2)} mm</dd>
            <dt>{t('panels.programStock')}</dt>
            <dd class="tabular">{mock.loadedJob.thicknessMm.toFixed(2)} mm</dd>
            <dt>{t('panels.programBounds')}</dt>
            <dd class="tabular">{mock.loadedJob.sizeXMm} × {mock.loadedJob.sizeYMm} mm</dd>
          </dl>
        </Section>
      {/if}

      <Section
        id="a.setup"
        title={t('panels.secSetup')}
        step={2}
        phase={mock.cockpitPhase}
        expertMode={mock.expertMode}
      >
        <ManualZeroPanel onOpenDiagram={(k) => (openDiagram = k)} />
      </Section>

      <Section
        id="a.goto"
        title={t('panels.secGoTo')}
        step={3}
        phase={mock.cockpitPhase}
        expertMode={mock.expertMode}
      >
        <GoToCoordinates />
      </Section>

      <Section
        id="a.jog"
        title={t('panels.secJog')}
        step={4}
        phase={mock.cockpitPhase}
        expertMode={mock.expertMode}
        pinnable={true}
      >
        <JogPad keyboardBlocked={paletteOpen || remoteModalOpen} />
      </Section>
    </aside>

    <main class="workspace">
      <WorkspaceScenarios onOpenDiagram={(k) => (openDiagram = k)} />
    </main>

    <aside class="panel right">
      <div class="pinned-safety">
        <div class="sec-kicker">{t('panels.secControl')}</div>
        <SafetyCluster />
      </div>

      <div class="right-scroll">
        <Section
          id="a.coords"
          title={t('panels.secCoords')}
          phase={mock.cockpitPhase}
          expertMode={mock.expertMode}
        >
          <CoordinatesReadout layout="stacked" />
        </Section>

        <Section
          id="a.trust"
          title={t('panels.secTrust')}
          phase={mock.cockpitPhase}
          expertMode={mock.expertMode}
        >
          <TrustStrip />
        </Section>

        <Section
          id="a.alerts"
          title={t('panels.secMessages')}
          phase={mock.cockpitPhase}
          expertMode={mock.expertMode}
        >
          {#snippet collapsedBadge()}
            {#if mock.hasActiveAlarm}
              <span role="alert">
                <button
                  type="button"
                  class="alarm-collapsed-pill"
                  onclick={() => panelPrefs.reveal('a.alerts', mock.cockpitPhase, mock.expertMode, 'alerts')}
                >
                  <ShieldAlert size={11} />
                  {t('blockers.alarmCollapsed')}
                </button>
              </span>
            {/if}
          {/snippet}
          <Alerts alerts={activeAlerts} />
          {#if mock.situation === 'alarm'}
            <button class="btn primary mt8" type="button" onclick={() => mock.resetAlarm()}>
              <RotateCcw size={13} />{t('panels.btnResetAlarm')}
            </button>
          {/if}
          {#if mock.expertMode}
            <div class="expert-box">
              <div class="sec-kicker">{t('panels.expertHeader')}</div>
              {#if mock.liveMode}
                <div class="sensor-strip" aria-label="État capteurs V2xx en direct">
                  <span class="sbadge" class:hit={!mock.in1ZPlateHigh}>
                    IN1 Z {!mock.in1ZPlateHigh ? 'CONTACT' : 'Libre'}
                  </span>
                  <span class="sbadge" class:hit={mock.in2XProx}>
                    IN2 X {mock.in2XProx ? 'ACTIF' : 'Libre'}
                  </span>
                  <span class="sbadge" class:hit={mock.in3YProx}>
                    IN3 Y {mock.in3YProx ? 'ACTIF' : 'Libre'}
                  </span>
                  <span class="sbadge" class:danger={mock.in4Stop}>
                    IN4 {mock.in4Stop ? 'STOP' : 'OK'}
                  </span>
                </div>
                {#if mock.liveHomingRepeatabilityMm}
                  <div class="rep-note tabular">
                    Répétabilité XY : X {mock.liveHomingRepeatabilityMm[0].toFixed(2)} · Y {mock.liveHomingRepeatabilityMm[1].toFixed(2)} mm
                  </div>
                {/if}
              {/if}
              <dl class="kv mono">
                <dt>{t('panels.expertCom6')}</dt><dd>CP210x 10C4:83C4</dd>
                <dt>{t('panels.expertCom7')}</dt>
                <dd>
                  {mock.spindleRpmConfirmed !== null
                    ? `${mock.spindleRpmConfirmed} tr/min`
                    : mock.liveMode
                      ? 'Inconnu (COM7 non lu)'
                      : mock.spindleRunning
                        ? 'RUN 14000'
                        : 'IDLE'}
                </dd>
                <dt>{t('panels.expertInputs')}</dt>
                <dd>
                  {#if daemon.snapshot}
                    IN1={daemon.snapshot.controller_state.reported_inputs['1'] ? '1' : '0'}
                    IN2={daemon.snapshot.controller_state.reported_inputs['2'] ? '1' : '0'}
                    IN3={daemon.snapshot.controller_state.reported_inputs['3'] ? '1' : '0'}
                    IN4={daemon.snapshot.controller_state.reported_inputs['4'] ? '1' : '0'}
                  {:else}
                    {mock.situation === 'alarm' ? 'IN4=OPEN' : 'IN1=0 IN2=1 IN3=1 IN4=1'}
                  {/if}
                </dd>
                <dt>{t('panels.expertOutputs')}</dt>
                <dd>
                  {#if daemon.snapshot}
                    OUT1={daemon.snapshot.controller_state.reported_outputs['1'] ? '1' : '0'}
                    OUT4={daemon.snapshot.controller_state.reported_outputs['4'] ? '1' : '0'}
                    OUT{mock.dustOutputPin}={mock.dustActive ? '1' : '0'}
                  {:else}
                    OUT1={mock.spindleRunning ? '1' : '0'} OUT{mock.dustOutputPin}={mock.dustActive ? '1' : '0'}
                  {/if}
                </dd>
                <dt>Tampon / Blocs</dt><dd>{daemon.snapshot?.controller_state.buffer_depth ?? 0}/8 · {mock.blocksConfirmed} ST50</dd>
                <dt>{t('panels.expertJournal')}</dt><dd>Ev {mock.completedEventIndex}/{mock.loadedJob?.events ?? 0}</dd>
                {#if daemon.snapshot}
                  <dt>Démon IPC</dt>
                  <dd>
                    PID {daemon.snapshot.daemon_pid} · IPC v{daemon.snapshot.protocol_version} · {daemon.snapshot.transport_name}
                  </dd>
                  <dt>Arrêts blur</dt><dd>{daemon.snapshot.blur_stop_count} · HB {daemon.snapshot.heartbeat_count}</dd>
                {/if}
              </dl>
              <div class="fault-row">
                <button class="btn sm" type="button" onclick={() => mock.injectFault('disconnect')}>
                  <ZapOff size={11} />Panne USB
                </button>
                <button class="btn sm" type="button" onclick={() => mock.injectFault('in4')}>
                  <ZapOff size={11} />Panne IN4
                </button>
              </div>
            </div>
          {/if}
        </Section>
      </div>
    </aside>
  </div>

  <StatusBar state={readinessState} label={readinessLabel}>
    <span class="sep"></span>
    <span>{connectionStatusLabel}</span>
    <span class="sep"></span>
    <span>{operatingModeLabel}</span>
    {#if mock.expertMode && daemon.isTauri}
      <span class="sep"></span>
      <span>COM7 : {daemon.spindleOnline ? 'OK' : 'Hors ligne'}</span>
    {/if}
    {#snippet right()}
      {#if daemon.isTauri && daemon.linkState === 'disconnected'}
        <button class="btn sm" type="button" onclick={() => void daemon.refresh()}>
          Reconnecter démon
        </button>
      {/if}
      <span>{t('status.profile')}</span>
    {/snippet}
  </StatusBar>
</div>

{#if mock.confirmation}
  <MotionConfirmation prompt={mock.confirmation} />
{/if}

<CommandPalette
  open={paletteOpen && !mock.confirmation}
  expertMode={mock.expertMode}
  situation={mock.situation}
  cockpitPhase={mock.cockpitPhase}
  units={ui.units}
  theme={theme.applied}
  liveMode={mock.liveMode}
  controllerConnection={mock.controllerConnection}
  daemonLink={daemon.linkState}
  authority={mock.liveMode
    ? mock.liveSpindleUnlocked
      ? 'LEVEL 7'
      : mock.liveDryRunUnlocked
        ? 'LEVEL 6'
        : 'LEVEL 5'
    : 'LEVEL 0'}
  v2xxUsbPresent={daemon.isTauri ? daemon.v2xxOnline : null}
  spindleUsbPresent={daemon.isTauri ? daemon.spindleOnline : null}
  coordinates={{
    units: ui.units,
    provenance: mock.positionProvenance,
    work: { x: mock.workX, y: mock.workY, z: mock.workZ },
    machine: { x: mock.machineX, y: mock.machineY, z: mock.machineZ },
  }}
  activeAlarms={paletteAlarms}
  canPause={mock.canPause}
  pauseStatus={palettePauseStatus}
  v2xxDiagnostics={mock.v2xxDiagnostics}
  onclose={() => (paletteOpen = false)}
  onstopjog={() => mock.stopJogOnBlur()}
  onrevealpanel={(_sectionId, target) => {
    if (target === 'load_file' && !mock.loadedJob) {
      // Reveal program / workspace load zone when no file is loaded yet.
      panelPrefs.guideExpanded = true;
    }
  }}
  onopenremotemodal={() => {
    remoteModalOpen = true;
  }}
  ontoggleunits={(next) => (ui.units = next)}
  ontoggletheme={(next) => theme.set(next)}
  ontogglelocale={(next) => i18n.set(next)}
  ontogglemode={(next) => mock.setExpertMode(next)}
  onrequestpause={() => mock.requestPause()}
/>

{#if remoteModalOpen}
  <RemoteControlModal
    status={mock.remoteSession}
    displayUnits={ui.units}
    oneTimePassword={mock.remoteOneTimePassword}
    onclose={() => (remoteModalOpen = false)}
    onstartsession={async (ttlSecs, locale, _units, address) => {
      await mock.startRemoteSession(ttlSecs, locale === 'en' ? 'en' : 'fr', address);
      if (mock.remoteError) throw new Error(mock.remoteError);
      return {
        status: mock.remoteSession,
        oneTimePassword: mock.remoteOneTimePassword ?? '',
      };
    }}
    onstopsession={async () => {
      await mock.stopRemoteSession(i18n.locale);
      if (mock.remoteError) throw new Error(mock.remoteError);
    }}
    onrevokeclient={async () => {
      await mock.revokeRemoteClient(i18n.locale);
      if (mock.remoteError) throw new Error(mock.remoteError);
    }}
    onexportca={async () => {
      if (daemon.isTauri) {
        return await daemon.exportRemoteCaCert();
      }
      return {
        pem: '-----BEGIN CERTIFICATE-----\nMOCK-FABSBP-WORKSHOP-CA\n-----END CERTIFICATE-----\n',
        fingerprintSha256: mock.remoteSession.tls_ca_fingerprint_sha256 ?? 'A1:B2:C3:D4',
      };
    }}
  />
{/if}

{#if openDiagram !== null}
  <Dialog title={t('diagrams.title')} onclose={() => (openDiagram = null)}>
    <div class="diag-tabs" role="tablist" aria-label={t('diagrams.title')}>
      {#each diagramKinds as dk (dk)}
        <button
          type="button"
          role="tab"
          aria-selected={openDiagram === dk}
          class:on={openDiagram === dk}
          onclick={() => (openDiagram = dk)}
        >
          {t(`diagrams.${dk}`)}
        </button>
      {/each}
    </div>
    <TechnicalDiagram
      kind={openDiagram}
      activeZSurface={mock.selectedZSurface}
      declaredZSurface={mock.loadedJob?.declaredZSurface ?? 'spoilboard'}
    />
  </Dialog>
{/if}

{#if ui.help}
  <Dialog title={t('help.title')} onclose={() => (ui.help = false)}>
    <h3>{t('help.shortcuts')}</h3>
    <dl class="keys">
      <dt><kbd>⌘K</kbd></dt><dd>{t('help.keys.palette')}</dd>
      <dt><kbd>?</kbd></dt><dd>{t('help.keys.help')}</dd>
      <dt><kbd>Espace</kbd></dt><dd>{t('help.keys.pause')}</dd>
      <dt><kbd>D</kbd></dt><dd>{t('help.keys.diagrams')}</dd>
    </dl>
  </Dialog>
{/if}

<div class="toasts" aria-live="polite">
  {#each ui.toasts as toast (toast.id)}
    <div class="toast">{toast.text}</div>
  {/each}
</div>

<style>
  .app {
    display: grid;
    grid-template-rows: auto auto 1fr auto;
    height: 100vh;
    min-width: 0;
  }

  .sim-bar {
    display: flex;
    align-items: center;
    gap: var(--s2);
    padding: 4px var(--s3);
    background: var(--bg-panel);
    border-bottom: 1px solid var(--border);
    flex-wrap: wrap;
  }

  .sim-badge {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 2px 8px;
    border-radius: var(--radius);
    background: var(--warning-tint);
    border: 1px solid var(--warning-border);
    color: var(--warning);
    font-size: var(--fs-xs);
    font-weight: 700;
    letter-spacing: 0.03em;
  }

  .sim-group {
    display: flex;
    padding: 2px;
    gap: 2px;
    background: var(--segment-track);
    border: 1px solid var(--border);
    border-radius: var(--radius);
  }

  .sim-group button {
    border: 0;
    border-radius: 3px;
    background: none;
    color: var(--text-muted);
    font-size: var(--fs-xs);
    padding: 3px 7px;
    font-weight: 500;
  }

  .sim-group button.on {
    background: var(--bg-elevated);
    color: var(--text-primary);
    box-shadow: inset 0 0 0 1px var(--border-strong);
  }

  .right-tools {
    margin-left: auto;
    display: flex;
    align-items: center;
    gap: var(--s2);
  }

  .btn.sm {
    height: 24px;
    font-size: var(--fs-xs);
    padding: 0 var(--s2);
  }

  .main {
    display: grid;
    grid-template-columns: 304px minmax(0, 1fr) 316px;
    min-height: 0;
  }

  @media (max-width: 1180px) {
    .main {
      grid-template-columns: 276px minmax(0, 1fr) 288px;
    }
  }

  .panel {
    background: var(--bg-panel);
    min-height: 0;
    display: flex;
    flex-direction: column;
  }

  .panel.left {
    border-right: 1px solid var(--border);
    overflow-y: auto;
  }

  .panel.right {
    border-left: 1px solid var(--border);
    overflow: hidden;
  }

  .pinned-safety {
    padding: var(--s3);
    border-bottom: 1px solid var(--border);
    background: var(--bg-chrome);
    flex: none;
  }

  .right-scroll {
    flex: 1;
    overflow-y: auto;
    min-height: 0;
  }

  .sec-kicker {
    font-size: var(--fs-xs);
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--text-section);
    margin-bottom: var(--s2);
  }

  .workspace {
    padding: var(--s3);
    background: var(--bg-workspace);
    min-width: 0;
    min-height: 0;
  }

  .kv {
    display: grid;
    grid-template-columns: 1fr auto;
    gap: 5px var(--s2);
    margin: 0;
    font-size: var(--fs-sm);
  }

  .kv dt { color: var(--text-secondary); }
  .kv dd { margin: 0; text-align: right; color: var(--text-primary); font-weight: 500; }
  .kv dd.accent { color: var(--info); }
  .kv.mono dd { font-family: var(--mono); font-size: var(--fs-xs); }

  .expert-box {
    margin-top: var(--s3);
    padding-top: var(--s2);
    border-top: 1px solid var(--divider);
  }

  .fault-row {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 6px;
    margin-top: var(--s2);
  }

  .mt8 {
    margin-top: var(--s2);
    width: 100%;
  }

  .diag-tabs {
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    gap: 3px;
    padding: 3px;
    margin-bottom: var(--s3);
    background: var(--segment-track);
    border: 1px solid var(--border);
    border-radius: var(--radius);
  }

  .diag-tabs button {
    border: 0;
    border-radius: 3px;
    background: none;
    color: var(--text-muted);
    font-size: var(--fs-xs);
    font-weight: 500;
    padding: 5px 6px;
  }

  .diag-tabs button.on {
    background: var(--bg-elevated);
    color: var(--text-primary);
    box-shadow: inset 0 0 0 1px var(--border-strong);
  }

  .keys {
    display: grid;
    grid-template-columns: 96px 1fr;
    gap: 6px var(--s3);
    margin: 0;
  }

  .keys dd { margin: 0; }

  kbd {
    display: inline-block;
    padding: 1px 6px;
    border: 1px solid var(--border-strong);
    border-radius: var(--radius);
    background: var(--bg-control);
    font: 500 var(--fs-sm) var(--font);
    color: var(--text-primary);
  }

  .toasts {
    position: fixed;
    bottom: 36px;
    left: 50%;
    transform: translateX(-50%);
    display: flex;
    flex-direction: column;
    gap: 6px;
    z-index: 900;
    pointer-events: none;
  }

  .toast {
    padding: 8px 14px;
    border-radius: var(--radius-lg);
    background: var(--tooltip-bg);
    color: var(--tooltip-text);
    font-size: var(--fs-sm);
    box-shadow: var(--shadow-pop);
  }

  .sensor-strip {
    display: grid;
    grid-template-columns: repeat(2, 1fr);
    gap: 4px;
    margin-bottom: 6px;
  }

  .sbadge {
    font-size: 10px;
    font-weight: 600;
    padding: 2px 5px;
    border-radius: 3px;
    background: var(--bg-elevated);
    border: 1px solid var(--border);
    color: var(--text-muted);
    text-align: center;
  }

  .sbadge.hit {
    background: var(--warning-tint);
    border-color: var(--warning-border);
    color: var(--warning);
  }

  .sbadge.danger {
    background: var(--danger-tint);
    border-color: var(--danger-border);
    color: var(--danger-text);
  }

  .rep-note {
    font-size: var(--fs-xs);
    color: var(--success);
    margin-bottom: 6px;
  }

  .sim-badge.live {
    border-color: var(--warning);
    background: var(--warning-tint);
    color: var(--warning);
  }

  .sim-badge.live.level6 {
    border-color: var(--info);
    background: var(--info-tint);
    color: var(--info);
  }

  .sim-badge.live.level7 {
    border-color: var(--warning-border);
    background: var(--warning-tint);
    color: var(--warning);
  }

  .alarm-collapsed-pill {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 1px 6px;
    border-radius: 999px;
    background: var(--danger-tint);
    border: 1px solid var(--danger-border);
    color: var(--danger-text);
    font-size: 10px;
    font-weight: 700;
    white-space: nowrap;
    cursor: pointer;
  }

  .alarm-collapsed-pill:hover {
    filter: brightness(1.08);
  }
</style>
