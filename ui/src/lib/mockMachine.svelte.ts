// État du poste de conduite FabSBP (M7B + M9.2).
// - En mode bureau Tauri v2 (`daemon.isTauri`), toutes les actions et coordonnées
//   sont pilotées par le processus isolé `fabsbp-daemon` (`SimulationEngine` M8)
//   sur socket Unix NDJSON (LEVEL 0 — faux contrôleur).
// - En mode navigateur hors Tauri (`npm run dev`), le simulateur en mémoire reste
//   pleinement fonctionnel pour la revue UX.
// Dimensions réelles confirmées par l'opérateur : X = 600 mm, Y = 1200 mm, Z = 152.4 mm.

import { ui } from './ui.svelte';
import { i18n, t } from './i18n.svelte';
import { panelPrefs, type CockpitPhase, type RevealTarget } from './panelPrefs.svelte';
import {
  daemon,
  type DaemonSnapshotDto,
  type JobPreviewDto,
  type OutputsDisarmStateDto,
  type RecoveryPlanDto,
  type RemoteSessionStatusDto,
  type RuntimeEtaSnapshotDto,
  type V2xxDiagnosticSnapshotDto,
  type WorkOriginPresetDto,
} from './daemonClient.svelte';
import type {
  JobSetupOverrideDto,
  JobSetupRequirementsDto,
  JobSetupStateDto,
  WorkflowSequenceKind,
  WorkflowSnapshotDto,
} from './profileTypes';

export const TABLE_X_MM = 600;
export const TABLE_Y_MM = 1200;
export const TABLE_Z_MM = 152.4;

export type ScenarioId = 'empty' | 'profile' | 'setup' | 'running' | 'paused' | 'recovery' | 'alarm';
export type SimSituation = 'idle' | 'ready' | 'running' | 'paused' | 'alarm';
export type TelemetryMode = 'estimated' | 'measured';
export type ZSurface = 'stock_top' | 'spoilboard';
export type PauseStatus = 'none' | 'requested' | 'confirmed';

export type StartExecutionMode =
  | 'simulation'
  | 'live_dry_run_l6'
  | 'live_spindle_l7'
  | 'guided_recovery_l6';

type SafetyChecks =
  | { kind: 'probe'; surface: ZSurface; expected: ZSurface | null; plateAndClip: boolean; observed: ZSurface | null }
  | {
      kind: 'start';
      file: string;
      executionMode: StartExecutionMode;
      spindleKeyMode: 'off' | 'on' | null;
      protection: boolean;
      emergencyStop: boolean;
      spindleKey: boolean;
    }
  | {
      kind: 'spindle';
      rpm: number | null;
      liveLevel7: boolean;
      clearZone: boolean;
      protection: boolean;
      emergencyStop: boolean;
      spindleKey: boolean;
    }
  | {
      kind: 'unlock_l7';
      m14Validated: boolean;
      noCutter: boolean;
      supervision: boolean;
      emergencyStop: boolean;
    }
  | {
      kind: 'apply_preset';
      presetName: string;
      machineX: number;
      machineY: number;
      isLegacy: boolean;
      otherProfileId: string | null;
      confirmed: boolean;
    };

export type SafetyConfirmation = SafetyChecks & {
  isCurrent: () => boolean;
  resolve: (accepted: boolean) => void;
};

export interface BlockingIssue {
  id: string;
  priority: 'alarm' | 'blocking';
  shortLabel: string;
  title: string;
  fullExplanation: string;
  actionLabel: string;
  target:
    | RevealTarget
    | 'live_level6'
    | 'confirm_xy_origin'
    | 'confirm_tool_fixture'
    | 'run_home_xy'
    | 'toggle_dust'
    | 'none';
  secondaryActionLabel?: string;
  secondaryTarget?: RevealTarget;
}

export interface WorkshopJob {
  id: string;
  name: string;
  sizeXMm: number;
  sizeYMm: number;
  thicknessMm: number;
  safeZMm: number;
  declaredZSurface: ZSurface;
  events: number;
  arcs: number;
  durationStr: string;
}

export const WORKSHOP_JOBS: WorkshopJob[] = [
  {
    id: 'test-air-m2',
    name: 'test-air-m2.sbp',
    sizeXMm: 40,
    sizeYMm: 40,
    thicknessMm: 10,
    safeZMm: 20,
    declaredZSurface: 'stock_top',
    events: 18,
    arcs: 1,
    durationStr: '00:24',
  },
  {
    id: 'tr9',
    name: 'tr9.sbp',
    sizeXMm: 567,
    sizeYMm: 449,
    thicknessMm: 18,
    safeZMm: 24,
    declaredZSurface: 'spoilboard',
    events: 2944,
    arcs: 72,
    durationStr: '05:34',
  },
  {
    id: 'contour-1',
    name: 'contour-1.sbp',
    sizeXMm: 52,
    sizeYMm: 750,
    thicknessMm: 10,
    safeZMm: 6,
    declaredZSurface: 'stock_top',
    events: 98,
    arcs: 0,
    durationStr: '04:26',
  },
  {
    id: 'trophee',
    name: 'trophee.sbp',
    sizeXMm: 116,
    sizeYMm: 113,
    thicknessMm: 19,
    safeZMm: 6,
    declaredZSurface: 'stock_top',
    events: 671,
    arcs: 0,
    durationStr: '01:58',
  },
];

export function formatSecondsHms(seconds: number): string {
  const total = Math.max(0, Math.round(seconds));
  const h = Math.floor(total / 3600);
  const m = Math.floor((total % 3600) / 60);
  const s = total % 60;
  const pad = (n: number) => String(n).padStart(2, '0');
  return h > 0 ? `${pad(h)}:${pad(m)}:${pad(s)}` : `${pad(m)}:${pad(s)}`;
}

function isTrustTrusted(val: unknown): boolean {
  return val === 'Trusted';
}

class MockMachine {
  scenario = $state<ScenarioId>(daemon.isTauri ? 'empty' : 'setup');
  situation = $state<SimSituation>(daemon.isTauri ? 'idle' : 'ready');
  executionLifecycle = $state<string>('Idle');
  pauseRequestPending = $state(false);
  positionProvenance = $state<'unknown' | 'simulated' | 'queue_projected' | 'controller_st50'>(
    daemon.isTauri ? 'simulated' : 'simulated',
  );
  telemetryMode = $state<TelemetryMode>('estimated');
  expertMode = $state(false);

  // Programme chargé + géométrie réelle issue de `fabsbp-sbp` côté démon (M9.2).
  loadedJob = $state<WorkshopJob | null>(daemon.isTauri ? null : WORKSHOP_JOBS[0]);
  livePreview = $state.raw<JobPreviewDto | null>(null);
  completedEventIndex = $state(0);
  preflightBlockers = $state<string[]>([]);
  recoveryPlan = $state.raw<RecoveryPlanDto | null>(null);
  recoveryRefusalReason = $state<string | null>(null);
  recoveryJournalFile = $state<string | null>(null);
  workOriginPresets = $state<WorkOriginPresetDto[]>([]);
  workOriginStoreError = $state<string | null>(null);
  etaSnapshot = $state.raw<RuntimeEtaSnapshotDto | null>(null);
  blocksBuffered = $state(0);
  blocksConfirmed = $state(0);
  spindleRpmConfirmed = $state<number | null>(null);

  // Profil actif, exigences résolues et réglages temporaires de tâche (`M9.3` / `R-025`).
  activeProfileId = $state('shopbot-prs-atelier');
  activeProfileName = $state('ShopBot PRS — Atelier (600 × 1200 mm)');
  activeProfileRevision = $state(4);
  activeProfileLifecycle = $state('draft');
  activeProfilePlaceholderCount = $state(5);
  activeProfileIsFallback = $state(false);
  activeJobOverride = $state.raw<JobSetupOverrideDto | null>(null);
  resolvedRequirements = $state.raw<JobSetupRequirementsDto>({
    required_homing_axes: ['X', 'Y'],
    require_xy_origin: true,
    required_z_surface: 'spoilboard',
    required_z_method: 'motorized_z_plate',
    require_tool_and_fixture_check: true,
    require_dust_extraction_ready: true,
  });
  jobSetupState = $state.raw<JobSetupStateDto | null>(null);
  workflow = $state.raw<WorkflowSnapshotDto>({
    pre_job_steps: [],
    tool_change_steps: [],
    post_job_steps: [],
    pre_job_ready: true,
    post_probe_retract: 'safe_z',
    recent_log: [],
  });

  // Confiance physique granulaire (XY Home, X0, Y0, Z0 + surface Z0).
  xyHomed = $state(!daemon.isTauri);
  xOriginTrusted = $state(!daemon.isTauri);
  yOriginTrusted = $state(!daemon.isTauri);
  zRefTrusted = $state(!daemon.isTauri);
  toolFixtureConfirmed = $state(!daemon.isTauri);
  establishedZSurface = $state<ZSurface>('spoilboard');

  // The selector specifies the next zero. Only an explicit zeroing operation establishes it.
  private nextZSurface = $state<ZSurface | null>(null);
  selectedZSurface = $derived(this.nextZSurface ?? this.establishedZSurface);
  // Sorties accessoires (aspiration manuelle sur sortie libre OUT5..OUT12).
  dustOutputPin = $state(5);
  dustActive = $state(false);
  dustAutoWithSpindle = $state(false);

  // Coordonnées en mm (modèle interne toujours en mm, plateau 600 × 1200 mm).
  originOffsetX = $state(16.0);
  originOffsetY = $state(80.0);
  originOffsetZ = $state(20.0);

  workX = $state(0.0);
  workY = $state(0.0);
  workZ = $state(25.0);

  machineX = $derived(this.workX + this.originOffsetX);
  machineY = $derived(this.workY + this.originOffsetY);
  machineZ = $derived(this.workZ + this.originOffsetZ);

  // Pause & intervention manuelle.
  joggedDuringPause = $state(false);

  // Reprise guidée.
  recoveryChecks = $state({
    tool: false,
    stock: false,
    rehome: false,
    clearPath: false,
  });

  recoveryReady = $derived(
    this.recoveryChecks.tool &&
      this.recoveryChecks.stock &&
      this.recoveryChecks.rehome &&
      this.recoveryChecks.clearPath,
  );

  // État liaison V2xx réelle (`M12.1` / `M12.2` / `M13` / `M15`).
  liveMode = $state(false);
  controllerConnection = $state<string>('Disconnected');
  controllerConnected = $derived(
    this.liveMode
      ? this.controllerConnection === 'ConnectedActive'
      : daemon.isTauri && daemon.v2xxOnline,
  );
  liveDryRunUnlocked = $state(false);
  liveSpindleUnlocked = $state(false);
  liveOutputsDisarmState = $state<OutputsDisarmStateDto>('confirmed_off');
  liveOut1Active = $state(false);
  liveInhibitedOutputs = $state(0);
  liveMoving = $state(false);
  liveLastError = $state<string | null>(null);
  liveActiveOperation = $state<string | null>(null);
  livePlateReminder = $state(false);
  liveHomingRepeatabilityMm = $state<[number, number] | null>(null);
  liveZProbeRepeatabilityMm = $state<number | null>(null);
  in1ZPlateHigh = $state(true);
  in2XProx = $state(false);
  in3YProx = $state(false);
  in4Stop = $state(false);

  // Diagnostic passif V2xx / COM7 / tampon 8 emplacements (`R-028`, zéro échange USB supplémentaire).
  v2xxDiagnostics = $state<V2xxDiagnosticSnapshotDto>({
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
    buffer_observed_epoch_ms: null,
    blocks_buffered_total: 0,
    blocks_confirmed_total: 0,
  });

  // État public de la télécommande mobile Wi-Fi (`R-031` — le mot de passe temporaire n'est jamais dans le snapshot).
  remoteSession = $state<RemoteSessionStatusDto>({
    active: false,
    listen_port: null,
    listen_urls: [],
    started_at_epoch_ms: null,
    expires_at_epoch_ms: null,
    remaining_secs: 0,
    locale: 'fr',
    display_units: 'mm',
    tls_ca_fingerprint_sha256: null,
    tls_leaf_fingerprint_sha256: null,
    connected_client: null,
    active_controller: 'desktop',
  });
  remoteOneTimePassword = $state<string | null>(null);
  remoteBusy = $state(false);
  remoteError = $state<string | null>(null);

  // Vérification de cohérence Z0 établi vs Z déclaré par le fichier .sbp.
  // En LEVEL 6 (exécution à vide sans fraise, Z0 haut en l'air), la surface matière n'est pas bloquante.
  isAirRun = $derived(this.liveMode && this.liveDryRunUnlocked && !this.liveSpindleUnlocked);
  zSurfaceMismatch = $derived(
    !this.isAirRun &&
      this.loadedJob !== null &&
      this.zRefTrusted &&
      this.establishedZSurface !== this.loadedJob.declaredZSurface,
  );

  // Vérification de débordement plateau 600 × 1200 mm selon l'origine travail active.
  envelopeOutOfBounds = $derived.by(() => {
    if (this.liveMode && !this.xyHomed) {
      return false;
    }
    if (this.livePreview) {
      const minX = this.originOffsetX + this.livePreview.bounds_min_mm[0];
      const maxX = this.originOffsetX + this.livePreview.bounds_max_mm[0];
      const minY = this.originOffsetY + this.livePreview.bounds_min_mm[1];
      const maxY = this.originOffsetY + this.livePreview.bounds_max_mm[1];
      return minX < -0.01 || maxX > TABLE_X_MM + 0.01 || minY < -0.01 || maxY > TABLE_Y_MM + 0.01;
    }
    return false;
  });

  // Progression simulée en mode navigateur hors démon (null = progression indisponible).
  simProgressPct = $state<number | null>(null);
  private simProgressTimer: ReturnType<typeof setInterval> | null = null;
  private simPauseTimer: ReturnType<typeof setTimeout> | null = null;

  cockpitPhase = $derived<CockpitPhase>(
    this.situation === 'running' ? 'running' : this.situation === 'paused' ? 'paused' : 'prep',
  );

  pauseStatus = $derived.by<PauseStatus>(() => {
    if (this.pauseRequestPending || this.executionLifecycle === 'PauseRequested') {
      return 'requested';
    }
    if (
      this.situation === 'paused' &&
      (this.executionLifecycle === 'PauseConfirmed' ||
        this.executionLifecycle === 'ManualIntervention' ||
        this.executionLifecycle === 'ResumePreparation')
    ) {
      return 'confirmed';
    }
    return 'none';
  });

  hasActiveAlarm = $derived(
    this.situation === 'alarm' || (this.liveMode && this.in4Stop) || daemon.lastError !== null,
  );

  activeAlarmMessage = $derived.by<string | null>(() => {
    if (this.situation === 'alarm') {
      return daemon.lastError ?? this.liveLastError ?? t('panels.alarmMsg');
    }
    if (this.liveMode && this.in4Stop) {
      return t('panels.alarmMsg');
    }
    if (daemon.lastError) {
      return daemon.lastError;
    }
    return null;
  });

  knownProgressPct = $derived.by<number | null>(() => {
    if (this.etaSnapshot && Number.isFinite(this.etaSnapshot.progress_pct)) {
      return Math.max(0, Math.min(100, this.etaSnapshot.progress_pct));
    }
    if (daemon.isTauri) {
      if (this.loadedJob && this.loadedJob.events > 0 && this.completedEventIndex > 0) {
        return Math.max(0, Math.min(100, (this.completedEventIndex / this.loadedJob.events) * 100));
      }
      return null;
    }
    return this.simProgressPct;
  });

  progressPct = $derived(this.knownProgressPct ?? 0);

  formatKnownProgress(): string | null {
    const pct = this.knownProgressPct;
    if (pct === null || !Number.isFinite(pct)) return null;
    const loc = i18n.locale === 'en' ? 'en-US' : 'fr-FR';
    const num = pct.toLocaleString(loc, { minimumFractionDigits: 1, maximumFractionDigits: 1 });
    return i18n.locale === 'en' ? `${num}%` : `${num} %`;
  }

  elapsedFormatted = $derived.by(() => {
    if (this.etaSnapshot) return formatSecondsHms(this.etaSnapshot.elapsed_active_s);
    if (this.knownProgressPct === null) return '—';
    const plannedS = 360;
    return formatSecondsHms((plannedS * this.knownProgressPct) / 100);
  });

  remainingFormatted = $derived.by(() => {
    if (this.etaSnapshot) return formatSecondsHms(this.etaSnapshot.remaining_adjusted_s);
    if (this.situation === 'ready') return this.loadedJob?.durationStr ?? '—';
    if (this.knownProgressPct === null) return '—';
    const plannedS = 360;
    return formatSecondsHms((plannedS * (100 - this.knownProgressPct)) / 100);
  });

  plannedFormatted = $derived(
    this.etaSnapshot
      ? formatSecondsHms(this.etaSnapshot.planned_total_s)
      : (this.loadedJob?.durationStr ?? '—'),
  );

  /** Liste ordonnée et dédupliquée des motifs distincts empêchant le démarrage (`R-039`). */
  blockingIssues = $derived.by<BlockingIssue[]>(() => {
    const issues: BlockingIssue[] = [];
    const expectedSurface = this.loadedJob?.declaredZSurface ?? this.resolvedRequirements.required_z_surface;
    const expectedPhrase =
      expectedSurface === 'spoilboard'
        ? t('blockers.zSurfaceSpoilboardPhrase')
        : t('blockers.zSurfaceStockPhrase');
    const actualPhrase =
      this.establishedZSurface === 'spoilboard'
        ? t('blockers.zSurfaceSpoilboardPhrase')
        : t('blockers.zSurfaceStockPhrase');

    if (this.situation === 'alarm' || (this.liveMode && this.in4Stop)) {
      issues.push({
        id: 'alarm',
        priority: 'alarm',
        shortLabel: t('blockers.alarmShort'),
        title: t('blockers.alarmTitle'),
        fullExplanation: this.activeAlarmMessage ?? t('blockers.alarmExplain'),
        actionLabel: t('blockers.alarmAction'),
        target: 'alarm',
      });
    }

    if (this.liveMode && !this.liveDryRunUnlocked) {
      issues.push({
        id: 'live_level5',
        priority: 'blocking',
        shortLabel: t('blockers.level5Short'),
        title: t('blockers.level5Title'),
        fullExplanation: t('blockers.level5Explain'),
        actionLabel: t('blockers.level5Action'),
        target: 'live_level6',
      });
    }

    if (!this.loadedJob) {
      issues.push({
        id: 'no_file',
        priority: 'blocking',
        shortLabel: t('blockers.noFileShort'),
        title: t('blockers.noFileTitle'),
        fullExplanation: t('blockers.noFileExplain'),
        actionLabel: t('blockers.noFileAction'),
        target: 'load_file',
      });
    }

    if (this.pauseStatus === 'requested') {
      issues.push({
        id: 'pause_requested_pending',
        priority: 'blocking',
        shortLabel: t('blockers.pausePendingShort'),
        title: t('blockers.pausePendingTitle'),
        fullExplanation: t('blockers.pausePendingExplain'),
        actionLabel: t('blockers.pausePendingAction'),
        target: 'none',
      });
    }

    if (this.loadedJob && this.zSurfaceMismatch) {
      issues.push({
        id: 'z_surface_mismatch',
        priority: 'blocking',
        shortLabel: t('blockers.zMismatchShort'),
        title: t('blockers.zMismatchTitle'),
        fullExplanation: t('blockers.zMismatchExplain', {
          expected: expectedPhrase,
          actual: actualPhrase,
        }),
        actionLabel: t('blockers.zAction'),
        target: 'z_reference',
      });
    } else if (!this.zRefTrusted) {
      issues.push({
        id: 'z_ref_missing',
        priority: 'blocking',
        shortLabel: t('blockers.zMissingShort'),
        title: t('blockers.zMissingTitle'),
        fullExplanation: t('blockers.zMissingExplain', { expected: expectedPhrase }),
        actionLabel: t('blockers.zAction'),
        target: 'z_reference',
      });
    }

    if (!this.liveMode && !this.xyHomed) {
      issues.push({
        id: 'xy_not_homed',
        priority: 'blocking',
        shortLabel: t('blockers.xyHomeShort'),
        title: t('blockers.xyHomeTitle'),
        fullExplanation: t('blockers.xyHomeExplain'),
        actionLabel: t('blockers.xyHomeAction'),
        target: 'run_home_xy',
        secondaryActionLabel: t('blockers.xyOriginAction'),
        secondaryTarget: 'homing_xy',
      });
    }

    if (!this.xOriginTrusted || !this.yOriginTrusted) {
      const explain =
        !this.xOriginTrusted && !this.yOriginTrusted
          ? t('blockers.xyOriginExplain')
          : !this.xOriginTrusted
            ? t('blockers.xyOriginExplainPartialX')
            : t('blockers.xyOriginExplainPartialY');
      issues.push({
        id: 'xy_origin_unconfirmed',
        priority: 'blocking',
        shortLabel: t('blockers.xyOriginShort'),
        title: t('blockers.xyOriginTitle'),
        fullExplanation: explain,
        actionLabel: t('blockers.xyOriginConfirmAction'),
        target: 'confirm_xy_origin',
        secondaryActionLabel: t('blockers.xyOriginAction'),
        secondaryTarget: 'xy_origin',
      });
    }

    if (
      daemon.isTauri &&
      !this.liveMode &&
      this.resolvedRequirements.require_tool_and_fixture_check &&
      !this.toolFixtureConfirmed
    ) {
      issues.push({
        id: 'tool_fixture_unconfirmed',
        priority: 'blocking',
        shortLabel: t('blockers.toolFixtureShort'),
        title: t('blockers.toolFixtureTitle'),
        fullExplanation: t('blockers.toolFixtureExplain'),
        actionLabel: t('blockers.toolFixtureAction'),
        target: 'confirm_tool_fixture',
      });
    }

    if (this.envelopeOutOfBounds) {
      issues.push({
        id: 'envelope_oob',
        priority: 'blocking',
        shortLabel: t('blockers.oobShort'),
        title: t('blockers.oobTitle'),
        fullExplanation: t('blockers.oobExplain'),
        actionLabel: t('blockers.oobAction'),
        target: 'xy_origin',
      });
    }

    if (this.joggedDuringPause) {
      issues.push({
        id: 'pause_intervention',
        priority: 'blocking',
        shortLabel: t('blockers.interventionShort'),
        title: t('blockers.interventionTitle'),
        fullExplanation: t('blockers.interventionExplain'),
        actionLabel: t('blockers.interventionAction'),
        target: 'pause_reentry',
      });
    }

    if (this.scenario === 'recovery' && !this.recoveryReady) {
      issues.push({
        id: 'recovery_checks',
        priority: 'blocking',
        shortLabel: t('blockers.recoveryShort'),
        title: t('blockers.recoveryTitle'),
        fullExplanation: t('blockers.recoveryExplain'),
        actionLabel: t('blockers.recoveryAction'),
        target: 'recovery',
      });
    }

    // Ajoute les blocages preflight du démon qui ne doublonnent pas un motif déjà structuré.
    const coveredIds = new Set(issues.map((i) => i.id));
    let dustAdded = false;
    for (let idx = 0; idx < this.preflightBlockers.length; idx += 1) {
      const msg = this.preflightBlockers[idx];
      const low = msg.toLowerCase();
      if (
        (coveredIds.has('xy_not_homed') && (low.includes('référencement') || low.includes('homing'))) ||
        (coveredIds.has('xy_origin_unconfirmed') &&
          (low.includes('origine xy') || low.includes('origine travail') || low.includes('x0') || low.includes('y0'))) ||
        ((coveredIds.has('z_surface_mismatch') || coveredIds.has('z_ref_missing')) &&
          (low.includes('référence z') || low.includes('surface z') || low.includes('z0'))) ||
        (coveredIds.has('tool_fixture_unconfirmed') &&
          (low.includes('outil') || low.includes('bridage') || low.includes('fraise'))) ||
        (coveredIds.has('envelope_oob') && low.includes('sort du plateau'))
      ) {
        continue;
      }
      if (low.includes('accessoires') || low.includes('aspiration')) {
        if (!dustAdded && !this.dustActive) {
          dustAdded = true;
          issues.push({
            id: 'dust_required',
            priority: 'blocking',
            shortLabel: t('blockers.dustShort'),
            title: t('blockers.dustTitle'),
            fullExplanation: t('blockers.dustExplain'),
            actionLabel: t('blockers.dustAction'),
            target: 'toggle_dust',
            secondaryTarget: 'dust',
          });
        }
        continue;
      }
      issues.push({
        id: `preflight:${idx}`,
        priority: 'blocking',
        shortLabel: t('blockers.preflightShort'),
        title: t('blockers.preflightTitle'),
        fullExplanation: msg,
        actionLabel: t('blockers.preflightAction'),
        target: 'alerts',
      });
    }

    return issues;
  });

  revealTarget(target: RevealTarget) {
    const phase = this.cockpitPhase;
    switch (target) {
      case 'z_reference':
        panelPrefs.reveal('a.setup', phase, this.expertMode, 'z_reference');
        break;
      case 'homing_xy':
        panelPrefs.reveal('a.setup', phase, this.expertMode, 'homing_xy');
        break;
      case 'xy_origin':
        panelPrefs.reveal('a.setup', phase, this.expertMode, 'xy_origin');
        break;
      case 'alarm':
      case 'alerts':
        panelPrefs.reveal('a.alerts', phase, this.expertMode, 'alerts');
        break;
      case 'dust':
        panelPrefs.reveal('a.trust', phase, this.expertMode, 'dust');
        break;
      case 'load_file':
        void this.openNativeSbpFile();
        break;
      case 'pause_reentry':
        this.prepareResumeAfterIntervention();
        break;
      case 'recovery':
        this.selectScenario('recovery');
        break;
      default:
        break;
    }
  }

  navigateToBlocker(issue: BlockingIssue) {
    switch (issue.target) {
      case 'confirm_xy_origin':
        this.confirmCurrentXyOrigin();
        break;
      case 'confirm_tool_fixture':
        this.confirmToolAndFixture();
        break;
      case 'run_home_xy':
        this.homeXY();
        break;
      case 'toggle_dust':
        if (!this.dustActive) this.toggleDust();
        break;
      case 'live_level6':
        void this.setLiveDryRunUnlocked(true);
        break;
      case 'none':
        break;
      default:
        this.revealTarget(issue.target);
        break;
    }
  }

  confirmCurrentXyOrigin() {
    if (this.situation === 'running') return;
    const targetX = this.xOriginTrusted ? this.originOffsetX : this.machineX;
    const targetY = this.yOriginTrusted ? this.originOffsetY : this.machineY;
    const clampedX = this.liveMode ? targetX : Math.max(0, Math.min(TABLE_X_MM, targetX));
    const clampedY = this.liveMode ? targetY : Math.max(0, Math.min(TABLE_Y_MM, targetY));

    if (daemon.isTauri) {
      void daemon
        .sendAction({ kind: 'sim_set_work_origin', x_mm: clampedX, y_mm: clampedY })
        .then(() => ui.toast(t('zero.xyConfirmedToast')))
        .catch((err) => ui.toast(String(err)));
      return;
    }

    this.originOffsetX = clampedX;
    this.originOffsetY = clampedY;
    this.workX = this.machineX - clampedX;
    this.workY = this.machineY - clampedY;
    this.xOriginTrusted = true;
    this.yOriginTrusted = true;
    ui.toast(t('zero.xyConfirmedToast'));
  }

  confirmToolAndFixture() {
    if (this.situation === 'running') return;
    if (daemon.isTauri) {
      void daemon
        .sendAction({ kind: 'sim_confirm_tool_fixture' })
        .then(() => ui.toast(t('zero.toolFixtureConfirmedToast')))
        .catch((err) => ui.toast(String(err)));
      return;
    }
    this.toolFixtureConfirmed = true;
    ui.toast(t('zero.toolFixtureConfirmedToast'));
  }

  manualSpindleActive = $state(false);
  spindleRunning = $derived(
    this.liveMode ? this.liveOut1Active : this.situation === 'running' || this.manualSpindleActive,
  );
  feedOverridePct = $state(100);
  jogStepMm = $state(10);
  jogSpeedMmS = $state(25);
  jogContinuous = $state(false);
  jogActiveAxis = $state<string | null>(null);
  private continuousTimer: ReturnType<typeof setInterval> | null = null;
  private continuousInFlight = false;
  private liveJogLeaseTimer: ReturnType<typeof setInterval> | null = null;
  private activeJogLeaseId: number | null = null;
  private jogStartSeq = 0;

  canStart = $derived.by(() => {
    // Reprendre est strictement réservé à une pause confirmée (jamais pendant `PauseRequested`).
    const stateAllowsStartOrResume =
      this.situation === 'ready' ||
      (this.situation === 'paused' && this.pauseStatus === 'confirmed');
    if (!stateAllowsStartOrResume || !this.motionAvailable) return false;
    if (daemon.isTauri && this.situation === 'ready' && !daemon.snapshot?.has_job_preview) return false;
    if (this.blockingIssues.length > 0) return false;
    if (!this.liveMode && daemon.isTauri && !this.workflow.pre_job_ready) return false;
    return true;
  });

  canPause = $derived(this.situation === 'running' && this.pauseStatus !== 'requested');
  canStop = $derived(
    this.liveMode || this.remoteSession.active || this.situation === 'running' || this.situation === 'paused' || this.manualSpindleActive,
  );

  confirmation = $state<SafetyConfirmation | null>(null);
  private stopGeneration = 0;
  private motionAvailable = $derived(
    (!daemon.isTauri || daemon.linkState === 'connected') &&
    !this.liveMoving && !this.jogActiveAxis && !(this.liveMode && this.in4Stop),
  );
  // En mode réel LEVEL 5/6, la broche est verrouillée ; elle se déverrouille uniquement en LEVEL 7 (M15).
  // La coupure manuelle (si déjà active) reste toujours autorisée sans condition ni modale.
  canToggleManualSpindle = $derived(
    this.manualSpindleActive ||
      (this.liveMode && this.liveOut1Active && this.situation !== 'running') ||
      ((!this.liveMode || this.liveSpindleUnlocked) &&
        this.motionAvailable &&
        this.situation !== 'running' &&
        this.situation !== 'alarm'),
  );
  // En mode réel (`LEVEL 6`), la reprise guidée exige en plus la confiance physique réconciliée (XY + X0/Y0 + Z0) et aucun refus d'identité.
  canCompleteGuidedRecovery = $derived.by(() => {
    if (this.recoveryRefusalReason !== null) return false;
    if (!this.recoveryReady) return false;
    if (this.liveMode) {
      return (
        this.recoveryPlan !== null &&
        this.liveDryRunUnlocked &&
        this.motionAvailable &&
        this.xyHomed &&
        this.xOriginTrusted &&
        this.yOriginTrusted &&
        this.zRefTrusted
      );
    }
    return true;
  });
  canProbeZ = $derived(this.motionAvailable && this.situation !== 'running' &&
    this.situation !== 'alarm' && (!this.liveMode || (this.in1ZPlateHigh && this.situation !== 'paused')));
  // Vérifier l'origine active (X0, Y0 en SafeZ) exige X0/Y0 ET Z0 fiables (`AUD-008`).
  canVerifyActiveOrigin = $derived(
    this.motionAvailable &&
      this.situation !== 'running' &&
      this.situation !== 'paused' &&
      this.situation !== 'alarm' &&
      this.xyHomed &&
      this.xOriginTrusted &&
      this.yOriginTrusted &&
      this.zRefTrusted,
  );
  confirmationReady = $derived.by(() => {
    const prompt = this.confirmation;
    if (!prompt || !prompt.isCurrent()) return false;
    if (prompt.kind === 'start') {
      return (
        prompt.protection &&
        prompt.emergencyStop &&
        (prompt.spindleKeyMode === null || prompt.spindleKey)
      );
    }
    if (prompt.kind === 'spindle') {
      const rpmOk =
        !prompt.liveLevel7 ||
        (prompt.rpm !== null && Number.isFinite(prompt.rpm) && prompt.rpm >= 6000 && prompt.rpm <= 18000);
      return (
        prompt.clearZone &&
        prompt.protection &&
        prompt.emergencyStop &&
        (!prompt.liveLevel7 || prompt.spindleKey) &&
        rpmOk
      );
    }
    if (prompt.kind === 'unlock_l7') {
      return (
        prompt.m14Validated &&
        prompt.noCutter &&
        prompt.supervision &&
        prompt.emergencyStop
      );
    }
    if (prompt.kind === 'apply_preset') {
      return prompt.confirmed;
    }
    return prompt.plateAndClip && prompt.observed === prompt.surface &&
      (!prompt.expected || prompt.expected === prompt.surface || this.isAirRun);
  });

  private async askForConfirmation(checks: SafetyChecks, eligible: () => boolean): Promise<boolean> {
    if (this.confirmation || !eligible()) return false;
    const job = this.loadedJob;
    const preview = this.livePreview;
    const live = this.liveMode;
    const dryRun = this.liveDryRunUnlocked;
    const spindleUnlocked = this.liveSpindleUnlocked;
    const profile = this.activeProfileId;
    const revision = this.activeProfileRevision;
    const pid = daemon.daemonPid;
    const planRevision = daemon.snapshot?.preview_revision;
    const hasPlan = daemon.snapshot?.has_job_preview;
    const generation = this.stopGeneration;
    const x = this.machineX;
    const y = this.machineY;
    const z = this.machineZ;
    const isCurrent = () => this.loadedJob === job && this.livePreview === preview &&
      this.liveMode === live && this.liveDryRunUnlocked === dryRun &&
      this.liveSpindleUnlocked === spindleUnlocked &&
      this.activeProfileId === profile && this.activeProfileRevision === revision &&
      daemon.daemonPid === pid && daemon.snapshot?.preview_revision === planRevision &&
      daemon.snapshot?.has_job_preview === hasPlan &&
      this.stopGeneration === generation && this.machineX === x && this.machineY === y &&
      this.machineZ === z && this.motionAvailable && eligible();
    if (!isCurrent()) return false;
    const accepted = await new Promise<boolean>((resolve) => {
      this.confirmation = { ...checks, isCurrent, resolve };
    });
    return accepted && isCurrent();
  }

  finishConfirmation(accept: boolean) {
    const prompt = this.confirmation;
    if (!prompt) return;
    if (accept && !prompt.isCurrent()) accept = false;
    if (accept && !this.confirmationReady) return;
    this.confirmation = null;
    prompt.resolve(accept);
  }

  private confirmProbe(surface: ZSurface, eligible: () => boolean) {
    const hasJob = !daemon.isTauri || daemon.snapshot?.has_job_preview;
    const expected = hasJob ? this.loadedJob?.declaredZSurface ?? null : null;
    return this.askForConfirmation(
      { kind: 'probe', surface, expected, plateAndClip: false, observed: null }, eligible,
    );
  }

  private confirmStart(eligible: () => boolean, forceGuidedRecoveryL6 = false) {
    if (!this.loadedJob) return false;
    const executionMode: StartExecutionMode = !this.liveMode
      ? 'simulation'
      : forceGuidedRecoveryL6
        ? 'guided_recovery_l6'
        : this.liveSpindleUnlocked
          ? 'live_spindle_l7'
          : 'live_dry_run_l6';
    const spindleKeyMode: 'off' | 'on' | null =
      executionMode === 'simulation'
        ? null
        : executionMode === 'live_spindle_l7'
          ? 'on'
          : 'off';
    return this.askForConfirmation(
      {
        kind: 'start',
        file: this.loadedJob.name,
        executionMode,
        spindleKeyMode,
        protection: false,
        emergencyStop: false,
        spindleKey: false,
      },
      eligible,
    );
  }

  private confirmUnlockLevel7(eligible: () => boolean) {
    return this.askForConfirmation(
      {
        kind: 'unlock_l7',
        m14Validated: false,
        noCutter: false,
        supervision: false,
        emergencyStop: false,
      },
      eligible,
    );
  }

  private confirmApplyPreset(
    presetName: string,
    machineX: number,
    machineY: number,
    isLegacy: boolean,
    otherProfileId: string | null,
    eligible: () => boolean,
  ) {
    return this.askForConfirmation(
      {
        kind: 'apply_preset',
        presetName,
        machineX,
        machineY,
        isLegacy,
        otherProfileId,
        confirmed: false,
      },
      eligible,
    );
  }

  private async confirmSpindleStart(eligible: () => boolean): Promise<{ accepted: boolean; rpm: number | null }> {
    const liveLevel7 = this.liveMode && this.liveSpindleUnlocked;
    const defaultRpm = this.spindleRpmConfirmed ?? this.livePreview?.spindle_rpm_programmed ?? (liveLevel7 ? 10000 : null);
    let chosenRpm: number | null = defaultRpm;
    const accepted = await this.askForConfirmation(
      {
        kind: 'spindle',
        rpm: defaultRpm,
        liveLevel7,
        clearZone: false,
        protection: false,
        emergencyStop: false,
        spindleKey: false,
      },
      () => {
        if (this.confirmation?.kind === 'spindle') {
          chosenRpm = this.confirmation.rpm;
        }
        return eligible();
      },
    );
    return { accepted, rpm: chosenRpm };
  }

  // Synchronise le poste de conduite depuis le snapshot autoritaire de `fabsbp-daemon` (M9.2).
  syncFromDaemon(snap: DaemonSnapshotDto, preview: JobPreviewDto | null) {
    this.liveMode = snap.live_mode;
    this.controllerConnection = snap.controller_state?.connection ?? 'Disconnected';
    this.liveDryRunUnlocked = snap.live_dry_run_unlocked;
    this.liveSpindleUnlocked = Boolean(snap.live_spindle_unlocked);
    this.liveOutputsDisarmState = snap.live_outputs_disarm_state ?? 'confirmed_off';
    this.liveOut1Active = Boolean(snap.controller_state.reported_outputs?.['1']);
    this.liveInhibitedOutputs = snap.live_inhibited_outputs;
    this.positionProvenance = snap.position_provenance ?? 'simulated';
    this.telemetryMode = this.positionProvenance === 'controller_st50' ? 'measured' : 'estimated';
    this.liveMoving = snap.live_moving;
    this.liveLastError = snap.live_last_error;
    this.liveActiveOperation = snap.live_active_operation;
    this.livePlateReminder = snap.live_plate_reminder;
    this.liveHomingRepeatabilityMm = snap.live_homing_repeatability_mm;
    this.liveZProbeRepeatabilityMm = snap.live_z_probe_repeatability_mm;
    const inputs = snap.controller_state.reported_inputs ?? {};
    this.in1ZPlateHigh = inputs['1'] !== undefined ? Boolean(inputs['1']) : true;
    this.in2XProx = Boolean(inputs['2']);
    this.in3YProx = Boolean(inputs['3']);
    this.in4Stop = Boolean(inputs['4']);
    this.livePreview = preview;
    this.completedEventIndex = snap.completed_event_index;
    this.dustActive = snap.dust_active;
    this.activeProfileId = snap.active_profile_id;
    this.activeProfileName = snap.active_profile_name;
    this.activeProfileRevision = snap.active_profile_revision;
    this.activeProfileLifecycle = snap.active_profile_lifecycle;
    this.activeProfilePlaceholderCount = snap.active_profile_placeholder_count;
    this.activeProfileIsFallback = snap.active_profile_is_fallback ?? false;
    this.activeJobOverride = snap.active_job_override;
    this.resolvedRequirements = snap.resolved_requirements;
    this.jobSetupState = snap.job_setup_state;
    this.workflow = snap.workflow;
    this.preflightBlockers = snap.preflight?.blockers ?? [];
    this.recoveryPlan = snap.recovery_plan;
    this.recoveryRefusalReason = snap.recovery_refusal_reason ?? null;
    this.recoveryJournalFile = snap.recovery_journal_file ?? null;
    if (snap.work_origin_presets) {
      this.workOriginPresets = snap.work_origin_presets;
    }
    this.workOriginStoreError = snap.work_origin_store_error ?? null;
    if (snap.v2xx_diagnostics) {
      this.v2xxDiagnostics = snap.v2xx_diagnostics;
    }
    if (snap.remote_control) {
      this.remoteSession = snap.remote_control;
      if (!snap.remote_control.active) {
        this.remoteOneTimePassword = null;
      }
    }

    if (preview) {
      const sizeX = Math.max(0, Math.round(preview.bounds_max_mm[0] - preview.bounds_min_mm[0]));
      const sizeY = Math.max(0, Math.round(preview.bounds_max_mm[1] - preview.bounds_min_mm[1]));
      const durationStr = formatSecondsHms(preview.planned_duration_s);
      const declaredZSurface = preview.declared_z_surface ?? this.resolvedRequirements.required_z_surface;
      const thicknessMm = preview.declared_material_thickness_mm ?? 18;
      const safeZMm = preview.declared_safe_z_mm ?? 20;
      if (
        !this.loadedJob ||
        this.loadedJob.name !== preview.source_file ||
        this.loadedJob.events !== preview.total_events ||
        this.loadedJob.sizeXMm !== sizeX ||
        this.loadedJob.sizeYMm !== sizeY ||
        this.loadedJob.declaredZSurface !== declaredZSurface
      ) {
        this.loadedJob = {
          id: preview.source_file,
          name: preview.source_file,
          sizeXMm: sizeX,
          sizeYMm: sizeY,
          thicknessMm,
          safeZMm,
          declaredZSurface,
          events: preview.total_events,
          arcs: 0,
          durationStr,
        };
      }
    }

    const ms = snap.machine_state;
    this.xyHomed = isTrustTrusted(ms.homed_axes['X']) && isTrustTrusted(ms.homed_axes['Y']);
    const xyOk = isTrustTrusted(ms.xy_work_origin_trust);
    this.xOriginTrusted =
      ms.x_work_origin_trust !== undefined ? isTrustTrusted(ms.x_work_origin_trust) : xyOk;
    this.yOriginTrusted =
      ms.y_work_origin_trust !== undefined ? isTrustTrusted(ms.y_work_origin_trust) : xyOk;
    this.zRefTrusted = isTrustTrusted(ms.z_reference_trust);
    this.toolFixtureConfirmed = Boolean(ms.tool_confirmed && ms.fixture_confirmed);
    if (ms.z_reference_surface) {
      this.establishedZSurface = ms.z_reference_surface;
    }

    const tel = snap.engine_telemetry;
    if (tel) {
      this.feedOverridePct = tel.feed_override_pct;
      this.joggedDuringPause = tel.manual_jog_during_pause && !tel.reentry_verified;
      this.blocksBuffered = tel.blocks_buffered_total;
      this.blocksConfirmed = tel.blocks_confirmed_total;
      this.spindleRpmConfirmed = tel.spindle_rpm_confirmed;
      this.originOffsetX = tel.work_origin_machine_mm.x;
      this.originOffsetY = tel.work_origin_machine_mm.y;
      this.originOffsetZ = tel.work_origin_machine_mm.z;
      this.etaSnapshot = tel.eta;
    }

    const reported = snap.controller_state.reported_position_mm;
    if (reported) {
      this.workX = reported.x;
      this.workY = reported.y;
      this.workZ = reported.z;
    }

    const lc = snap.execution_state.lifecycle;
    if (snap.live_mode || lc === 'Running' || lc === 'Faulted' || lc === 'Aborted') {
      this.manualSpindleActive = false;
    }
    this.executionLifecycle = lc;
    if (lc === 'Running') {
      this.situation = 'running';
      if (this.scenario !== 'profile') this.scenario = 'running';
    } else if (lc === 'PauseRequested' || lc === 'PauseConfirmed' || lc === 'ManualIntervention' || lc === 'ResumePreparation') {
      if (lc !== 'PauseRequested') {
        this.pauseRequestPending = false;
      }
      this.situation = 'paused';
      if (this.scenario !== 'profile') this.scenario = 'paused';
    } else if (lc === 'Faulted') {
      this.pauseRequestPending = false;
      this.situation = 'alarm';
      if (this.scenario !== 'profile') {
        this.scenario = snap.recovery_plan ? 'recovery' : 'alarm';
      }
    } else if (preview) {
      this.pauseRequestPending = false;
      this.situation = 'ready';
      if (this.scenario === 'empty' || this.scenario === 'running' || this.scenario === 'paused') {
        this.scenario = 'setup';
      }
    } else {
      this.pauseRequestPending = false;
      this.situation = 'idle';
      if (this.scenario !== 'profile') this.scenario = 'empty';
    }
  }

  async openNativeSbpFile() {
    if (this.situation === 'running' || this.situation === 'paused') {
      ui.toast('Fichier verrouillé pendant le job actif ou en pause — arrêtez d’abord le job.');
      return;
    }
    if (!daemon.isTauri) {
      this.loadJob(WORKSHOP_JOBS[0]);
      return;
    }
    try {
      const picked = await daemon.pickSbpFile();
      if (!picked) return;
      await this.loadDiskSbpFile(picked);
    } catch (err) {
      ui.toast(String(err));
    }
  }

  async loadDiskSbpFile(path: string) {
    try {
      const preview = await daemon.loadSbpPath(path);
      // Les références établies (XY Home, X0/Y0, Z0, outil) sont conservées toute la session
      // entre les fichiers ; au premier chargement de la session, le bandeau guidé accompagne
      // l'opérateur une seule fois.
      this.scenario = 'setup';
      ui.toast(t('empty.loadedToast', { file: preview.source_file }));
    } catch (err) {
      ui.toast(String(err));
    }
  }

  async setJobOverride(override: JobSetupOverrideDto | null) {
    const isEmpty =
      !override ||
      (!override.required_z_surface &&
        !override.required_z_method &&
        override.require_dust_extraction_ready == null &&
        !override.required_homing_axes);
    const normalized = isEmpty ? null : override;

    if (daemon.isTauri) {
      try {
        await daemon.setJobOverride(normalized);
        ui.toast(
          normalized
            ? 'Réglages temporaires appliqués pour ce fichier (profil machine inchangé).'
            : 'Retour aux réglages par défaut du profil machine.',
        );
      } catch (err) {
        ui.toast(String(err));
      }
      return;
    }

    this.activeJobOverride = normalized;
    this.resolvedRequirements = {
      required_homing_axes: normalized?.required_homing_axes ?? ['X', 'Y'],
      require_xy_origin: true,
      required_z_surface: normalized?.required_z_surface ?? 'spoilboard',
      required_z_method: normalized?.required_z_method ?? 'motorized_z_plate',
      require_tool_and_fixture_check: true,
      require_dust_extraction_ready: normalized?.require_dust_extraction_ready ?? true,
    };
    ui.toast(
      normalized
        ? 'Réglages temporaires appliqués pour ce fichier (profil machine inchangé).'
        : 'Retour aux réglages par défaut du profil machine.',
    );
  }

  async runWorkflowStep(sequence: WorkflowSequenceKind, stepIndex: number) {
    if (daemon.isTauri) {
      try {
        await daemon.runWorkflowStep(sequence, stepIndex);
        ui.toast('Étape de séquence exécutée (simulation).');
      } catch (err) {
        ui.toast(String(err));
      }
      return;
    }
    ui.toast('Exécution pas-à-pas disponible avec le démon bureau Tauri.');
  }

  async runPostJobSequence() {
    if (daemon.isTauri) {
      try {
        await daemon.runPostJobSequence();
        ui.toast('Séquence fin de tâche exécutée : dégagement Z, parcage et arrêt aspiration.');
      } catch (err) {
        ui.toast(String(err));
      }
      return;
    }
    this.dustActive = false;
    ui.toast('Séquence fin de tâche simulée.');
  }

  async triggerToolChange() {
    if (daemon.isTauri) {
      try {
        await daemon.triggerToolChange();
        ui.toast('Changement d’outil déclaré : Z0 invalidé, origine X0/Y0 conservée.');
      } catch (err) {
        ui.toast(String(err));
      }
      return;
    }
    this.zRefTrusted = false;
    ui.toast('Changement d’outil simulé : Z0 invalidé, X0/Y0 conservés.');
  }

  async goToToolChangePosition() {
    if (this.situation === 'running') return;
    if (daemon.isTauri) {
      try {
        await daemon.goToToolChange();
        ui.toast('Position changement d’outil atteinte (Z0 invalidé, X0/Y0 conservés).');
      } catch (err) {
        ui.toast(String(err));
      }
      return;
    }
    this.zRefTrusted = false;
    this.workX = 300 - this.originOffsetX;
    this.workY = 80 - this.originOffsetY;
    this.workZ = 120 - this.originOffsetZ;
    ui.toast('Position changement d’outil simulée (Z0 invalidé, X0/Y0 conservés).');
  }

  async connectLiveManual() {
    if (!daemon.isTauri) {
      ui.toast('Connexion V2xx réelle disponible uniquement dans l’application bureau Tauri.');
      return;
    }
    try {
      await daemon.connectLiveManual();
      ui.toast('ShopBot V2xx connectée en mode manuel (LEVEL 5 — OUT = 0x00, anti-veille actif).');
    } catch (err) {
      ui.toast(`Connexion V2xx refusée : ${String(err)}`);
    }
  }

  async disconnectLive() {
    if (!daemon.isTauri) return;
    this.stopContinuousJog();
    try {
      const snap = await daemon.disconnectLive();
      ui.toast(
        snap.live_outputs_disarm_state === 'confirmed_off'
          ? t('trust.disconnectedToast')
          : snap.live_last_error || t('trust.spindleLiveUnconfirmedTip'),
      );
    } catch (err) {
      ui.toast(String(err));
    }
  }

  async setLiveDryRunUnlocked(unlocked: boolean) {
    if (!daemon.isTauri || !this.liveMode) return;
    try {
      await daemon.setLiveDryRunUnlocked(unlocked);
      ui.toast(
        unlocked
          ? 'LEVEL 6 activé : exécution à vide autorisée (broche OFF, sorties 0xF0 inhibées).'
          : 'Retour en LEVEL 5 : mouvements manuels seuls.',
      );
    } catch (err) {
      ui.toast(String(err));
    }
  }

  startContinuousJog(axis: 'x' | 'y' | 'z', dir: 1 | -1) {
    if (this.situation === 'running' || this.situation === 'alarm') return;
    this.stopContinuousJog();
    const label = `${dir > 0 ? '+' : '-'}${axis.toUpperCase()}`;
    this.jogActiveAxis = label;

    if (daemon.isTauri && this.liveMode) {
      const spd = axis === 'z' ? Math.min(this.jogSpeedMmS, 35) : this.jogSpeedMmS;
      const seq = ++this.jogStartSeq;
      void daemon
        .startLiveContinuousJog(axis, dir, spd)
        .then(({ leaseId }) => {
          // If operator already released or started another jog before start returned, stop immediately.
          if (this.jogStartSeq !== seq || this.jogActiveAxis !== label) {
            void daemon.stopLiveMotion().catch(() => {});
            return;
          }
          this.activeJogLeaseId = leaseId;
          this.liveJogLeaseTimer = setInterval(() => {
            if (this.jogActiveAxis !== label || this.activeJogLeaseId !== leaseId) {
              this.clearLiveJogLeaseTimer();
              return;
            }
            void daemon.renewLiveContinuousJog(leaseId).catch(() => {
              this.stopContinuousJog();
            });
          }, 120);
        })
        .catch((err) => {
          if (this.jogStartSeq === seq) {
            this.jogActiveAxis = null;
          }
          ui.toast(String(err));
        });
      return;
    }

    const stepMm = axis === 'z' ? 1.5 : 5.0;

    const tick = () => {
      if (this.continuousInFlight) return;
      if (this.situation === 'running' || this.situation === 'alarm') {
        this.stopContinuousJog();
        return;
      }
      this.continuousInFlight = true;
      void this.nudgeDelta(axis, dir * stepMm).finally(() => {
        this.continuousInFlight = false;
      });
    };

    tick();
    this.continuousTimer = setInterval(tick, 90);
  }

  private clearLiveJogLeaseTimer() {
    if (this.liveJogLeaseTimer !== null) {
      clearInterval(this.liveJogLeaseTimer);
      this.liveJogLeaseTimer = null;
    }
    this.activeJogLeaseId = null;
  }

  stopContinuousJog(sendRemoteStop = true) {
    this.jogStartSeq += 1;
    this.clearLiveJogLeaseTimer();
    if (this.continuousTimer !== null) {
      clearInterval(this.continuousTimer);
      this.continuousTimer = null;
    }
    const wasActive = this.jogActiveAxis !== null;
    this.jogActiveAxis = null;
    // Only send remote stop for an actually active continuous jog — never double-send during a job Stop (`AUD-101`).
    if (sendRemoteStop && daemon.isTauri && this.liveMode && wasActive) {
      void daemon.stopLiveMotion().catch(() => {});
    }
  }

  async nudgeDelta(axis: 'x' | 'y' | 'z', delta: number) {
    if (this.situation === 'running' || this.situation === 'alarm') return;
    if (daemon.isTauri) {
      const dx_mm = axis === 'x' ? delta : 0;
      const dy_mm = axis === 'y' ? delta : 0;
      const dz_mm = axis === 'z' ? delta : 0;
      const speed_mm_s = this.liveMode
        ? axis === 'z'
          ? Math.min(this.jogSpeedMmS, 35)
          : this.jogSpeedMmS
        : null;
      try {
        await daemon.sendAction({ kind: 'sim_manual_jog', dx_mm, dy_mm, dz_mm, speed_mm_s });
      } catch (err) {
        this.stopContinuousJog();
        ui.toast(String(err));
      }
      return;
    }
    if (axis === 'x') {
      const nextMachine = Math.min(TABLE_X_MM, Math.max(0, this.machineX + delta));
      this.workX = Number((nextMachine - this.originOffsetX).toFixed(2));
    } else if (axis === 'y') {
      const nextMachine = Math.min(TABLE_Y_MM, Math.max(0, this.machineY + delta));
      this.workY = Number((nextMachine - this.originOffsetY).toFixed(2));
    } else {
      const nextMachine = Math.min(TABLE_Z_MM, Math.max(0, this.machineZ + delta));
      this.workZ = Number((nextMachine - this.originOffsetZ).toFixed(2));
    }
    if (this.situation === 'paused') {
      this.joggedDuringPause = true;
    }
  }

  setExpertMode(enabled: boolean) {
    this.expertMode = enabled;
    if (!enabled && this.scenario === 'profile') {
      this.scenario = this.loadedJob ? 'setup' : 'empty';
    }
  }

  private startSimProgressTimer() {
    this.stopSimProgressTimer();
    if (daemon.isTauri) return;
    this.simProgressTimer = setInterval(() => {
      if (this.situation !== 'running') {
        this.stopSimProgressTimer();
        return;
      }
      const cur = this.simProgressPct ?? 0;
      const step = (0.7 * this.feedOverridePct) / 100;
      const next = Math.min(99.5, Number((cur + step).toFixed(1)));
      this.simProgressPct = next;
    }, 250);
  }

  private stopSimProgressTimer() {
    if (this.simProgressTimer !== null) {
      clearInterval(this.simProgressTimer);
      this.simProgressTimer = null;
    }
  }

  private clearSimPauseTimer() {
    if (this.simPauseTimer !== null) {
      clearTimeout(this.simPauseTimer);
      this.simPauseTimer = null;
    }
  }

  selectScenario(next: ScenarioId) {
    if (next === 'profile' && !this.expertMode) {
      ui.toast('Le profil machine n’est accessible qu’en mode Expert.');
      return;
    }
    this.scenario = next;
    if (daemon.isTauri) {
      // En mode bureau Tauri, les onglets empty/profile/setup/recovery naviguent sans écraser l'état réel du démon.
      return;
    }

    this.stopSimProgressTimer();
    this.clearSimPauseTimer();
    this.pauseRequestPending = false;
    this.joggedDuringPause = false;
    this.nextZSurface = null;
    this.manualSpindleActive = false;
    if (next === 'empty') {
      this.loadedJob = null;
      this.situation = 'idle';
      this.executionLifecycle = 'Idle';
      this.simProgressPct = null;
      this.dustActive = false;
      return;
    }
    if (!this.loadedJob) this.loadedJob = WORKSHOP_JOBS[0];
    if (next === 'profile') {
      this.situation = 'ready';
      this.executionLifecycle = 'Idle';
      return;
    }
    if (next === 'setup') {
      this.situation = 'ready';
      this.executionLifecycle = 'Idle';
      this.simProgressPct = null;
      this.xyHomed = true;
      this.xOriginTrusted = true;
      this.yOriginTrusted = true;
      this.zRefTrusted = true;
      this.establishedZSurface = this.loadedJob.declaredZSurface;
      this.workX = 0;
      this.workY = 0;
      this.workZ = this.loadedJob.safeZMm;
      return;
    }
    if (next === 'running') {
      this.situation = 'running';
      this.executionLifecycle = 'Running';
      if (this.simProgressPct === null) this.simProgressPct = 14.5;
      this.xyHomed = true;
      this.xOriginTrusted = true;
      this.yOriginTrusted = true;
      this.zRefTrusted = true;
      this.establishedZSurface = this.loadedJob.declaredZSurface;
      this.workX = Math.min(this.loadedJob.sizeXMm * 0.55, 312.45);
      this.workY = Math.min(this.loadedJob.sizeYMm * 0.86, 386.1);
      this.workZ = 6.0;
      this.dustActive = true;
      this.startSimProgressTimer();
      return;
    }
    if (next === 'paused') {
      this.situation = 'paused';
      this.executionLifecycle = 'PauseConfirmed';
      this.xyHomed = true;
      this.xOriginTrusted = true;
      this.yOriginTrusted = true;
      this.zRefTrusted = true;
      this.establishedZSurface = this.loadedJob.declaredZSurface;
      this.workX = Math.min(this.loadedJob.sizeXMm * 0.55, 312.45);
      this.workY = Math.min(this.loadedJob.sizeYMm * 0.86, 386.1);
      this.workZ = this.loadedJob.safeZMm;
      return;
    }
    if (next === 'recovery') {
      this.situation = 'paused';
      this.executionLifecycle = 'Faulted';
      this.xyHomed = false;
      this.xOriginTrusted = false;
      this.yOriginTrusted = false;
      this.zRefTrusted = false;
      this.dustActive = false;
      this.recoveryChecks = { tool: false, stock: false, rehome: false, clearPath: false };
      return;
    }
    if (next === 'alarm') {
      this.situation = 'alarm';
      this.executionLifecycle = 'Faulted';
      this.xOriginTrusted = false;
      this.yOriginTrusted = false;
      this.zRefTrusted = false;
      this.dustActive = false;
    }
  }

  loadJob(job: WorkshopJob) {
    if (this.situation === 'running' || this.situation === 'paused') {
      ui.toast('Fichier verrouillé pendant le job actif ou en pause — arrêtez d’abord le job.');
      return;
    }
    if (daemon.isTauri) {
      const found = daemon.workshopFixtures.find((f) => f.name === job.name);
      if (found) {
        void this.loadDiskSbpFile(found.path);
        return;
      }
    }
    this.loadedJob = job;
    this.scenario = 'setup';
    this.situation = 'ready';
    this.executionLifecycle = 'Idle';
    this.simProgressPct = null;
    this.workX = 0;
    this.workY = 0;
    this.workZ = job.safeZMm;
    ui.toast(t('empty.loadedToast', { file: job.name }));
  }

  homeXY() {
    if (this.situation === 'running') return;
    if (daemon.isTauri) {
      void daemon
        .sendAction({ kind: 'sim_home_xy' })
        .then(() =>
          ui.toast(
            this.liveMode
              ? 'Référencement machine XY lancé (approches X sur IN2 puis Y sur IN3 — Stop disponible à tout instant).'
              : t('zero.homeToast'),
          ),
        )
        .catch((err) => ui.toast(String(err)));
      return;
    }
    this.xyHomed = true;
    this.workX = -this.originOffsetX;
    this.workY = -this.originOffsetY;
    ui.toast(t('zero.homeToast'));
  }

  setManualZero(axis: 'x' | 'y' | 'z') {
    if (this.situation === 'running') return;
    if (daemon.isTauri) {
      if (axis === 'x' || axis === 'y') {
        const pos =
          axis === 'x'
            ? this.liveMode
              ? this.machineX
              : Math.max(0, Math.min(TABLE_X_MM, this.machineX))
            : this.liveMode
              ? this.machineY
              : Math.max(0, Math.min(TABLE_Y_MM, this.machineY));
        void daemon
          .sendAction({ kind: 'sim_set_work_origin_axis', axis, position_mm: pos })
          .then(() => ui.toast(axis === 'x' ? t('zero.x0Toast') : t('zero.y0Toast')))
          .catch((err) => ui.toast(String(err)));
      } else {
        const surface = this.selectedZSurface;
        void daemon
          .sendAction({
            kind: 'sim_set_z_reference',
            surface,
            method: 'manual_shim_or_paper',
          })
          .then(() => {
            if (this.nextZSurface === surface) this.nextZSurface = null;
            const surfaceLabel =
              surface === 'spoilboard' ? t('zero.surfaceSpoilboard') : t('zero.surfaceStock');
            ui.toast(t('zero.z0ManualToast', { surface: surfaceLabel }));
          })
          .catch((err) => ui.toast(String(err)));
      }
      return;
    }

    if (axis === 'x') {
      this.originOffsetX = Math.max(0, Math.min(TABLE_X_MM, this.machineX));
      this.workX = 0;
      this.xOriginTrusted = true;
      ui.toast(t('zero.x0Toast'));
    } else if (axis === 'y') {
      this.originOffsetY = Math.max(0, Math.min(TABLE_Y_MM, this.machineY));
      this.workY = 0;
      this.yOriginTrusted = true;
      ui.toast(t('zero.y0Toast'));
    } else {
      const surface = this.selectedZSurface;
      this.establishedZSurface = surface;
      this.nextZSurface = null;
      this.originOffsetZ = Math.max(0, Math.min(TABLE_Z_MM, this.machineZ));
      this.workZ = 0;
      this.zRefTrusted = true;
      const surfaceLabel =
        surface === 'spoilboard' ? t('zero.surfaceSpoilboard') : t('zero.surfaceStock');
      ui.toast(t('zero.z0ManualToast', { surface: surfaceLabel }));
    }
  }

  async saveWorkOriginPreset(name: string, note?: string) {
    const clean = name.trim();
    if (!clean) {
      ui.toast('Saisissez un nom de repère XY avant d’enregistrer.');
      return;
    }
    if (!this.xyHomed || !this.xOriginTrusted || !this.yOriginTrusted) {
      ui.toast('Référencement XY (IN2/IN3) et X0/Y0 requis avant de mémoriser un repère.');
      return;
    }
    const sourceFile = this.loadedJob?.name ?? null;
    if (daemon.isTauri) {
      try {
        await daemon.sendAction({
          kind: 'save_work_origin_preset',
          name: clean,
          source_file: sourceFile,
          note: note?.trim() || null,
        });
        ui.toast(`Repère XY « ${clean} » mémorisé (X=${this.originOffsetX.toFixed(1)}, Y=${this.originOffsetY.toFixed(1)} mm).`);
      } catch (err) {
        ui.toast(String(err));
      }
      return;
    }
    const slugify = (s: string) =>
      s.trim().toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '') || 'repere-xy';
    const slug = slugify(clean);
    const provenance: WorkOriginPresetDto['provenance'] = this.liveMode ? 'live_machine' : 'simulated';
    const id = `${this.liveMode ? 'live' : 'sim'}::${slug}`;
    const preset: WorkOriginPresetDto = {
      id,
      name: clean,
      source_file: sourceFile,
      machine_x_mm: this.originOffsetX,
      machine_y_mm: this.originOffsetY,
      preferred_z_surface: this.zRefTrusted ? this.establishedZSurface : null,
      saved_at_epoch_ms: Date.now(),
      note: note?.trim() || null,
      provenance,
      profile_id: this.activeProfileId,
      profile_revision: this.activeProfileRevision,
    };
    this.workOriginPresets = [
      preset,
      ...this.workOriginPresets.filter((p) => {
        const compatible = this.liveMode
          ? p.provenance === 'live_machine' || p.provenance === 'legacy_unverified'
          : p.provenance === 'simulated';
        return !(compatible && (p.id === id || slugify(p.name) === slug));
      }),
    ];
    ui.toast(`Repère XY « ${clean} » mémorisé (X=${preset.machine_x_mm.toFixed(1)}, Y=${preset.machine_y_mm.toFixed(1)} mm).`);
  }

  async applyWorkOriginPreset(id: string) {
    if (this.situation === 'running' || this.situation === 'paused') {
      ui.toast('Restauration de repère interdite pendant un job actif ou en pause.');
      return;
    }
    if (!this.xyHomed) {
      ui.toast('Référencement absolu XY (IN2/IN3) requis avant de restaurer un repère mémorisé.');
      return;
    }
    const preset = this.workOriginPresets.find((p) => p.id === id);
    if (!preset) return;
    if (this.liveMode && preset.provenance === 'simulated') {
      ui.toast(`Restauration refusée sur machine réelle : le repère « ${preset.name} » provient d’une simulation.`);
      return;
    }
    const isLegacy = !preset.provenance || preset.provenance === 'legacy_unverified';
    const otherProfileId =
      preset.profile_id && preset.profile_id !== this.activeProfileId ? preset.profile_id : null;
    const needsRevalidation = isLegacy || otherProfileId !== null;
    if (needsRevalidation) {
      const accepted = await this.confirmApplyPreset(
        preset.name,
        preset.machine_x_mm,
        preset.machine_y_mm,
        isLegacy,
        otherProfileId,
        () => this.xyHomed && this.situation !== 'running' && this.situation !== 'paused',
      );
      if (!accepted) return;
    }
    if (daemon.isTauri) {
      try {
        await daemon.sendAction({
          kind: 'apply_work_origin_preset',
          id,
          confirm_unverified_or_other_profile: needsRevalidation,
        });
        ui.toast(`Origine XY « ${preset.name} » restaurée (Z0 inchangé).`);
      } catch (err) {
        ui.toast(String(err));
      }
      return;
    }
    const curMachineX = this.machineX;
    const curMachineY = this.machineY;
    this.originOffsetX = preset.machine_x_mm;
    this.originOffsetY = preset.machine_y_mm;
    this.workX = curMachineX - this.originOffsetX;
    this.workY = curMachineY - this.originOffsetY;
    this.xOriginTrusted = true;
    this.yOriginTrusted = true;
    // Strictly never alters Z0 (`R-029`).
    ui.toast(`Origine XY « ${preset.name} » restaurée (Z0 inchangé).`);
  }

  async deleteWorkOriginPreset(id: string) {
    if (daemon.isTauri) {
      try {
        await daemon.sendAction({ kind: 'delete_work_origin_preset', id });
      } catch (err) {
        ui.toast(String(err));
      }
      return;
    }
    this.workOriginPresets = this.workOriginPresets.filter((p) => p.id !== id);
  }

  /** Moves strictly to the ACTIVE trusted work origin (0, 0) at SafeZ, requiring Z0 trust (`AUD-008`). */
  verifyActiveOriginAtSafeZ() {
    if (!this.canVerifyActiveOrigin) {
      if (!this.zRefTrusted) {
        ui.toast('Vérification en SafeZ refusée : posez et validez d’abord Z0.');
      } else {
        ui.toast('Vérification refusée : référencement XY et origine X0/Y0 requis.');
      }
      return;
    }
    this.goToCoordinates('work', 0, 0, this.loadedJob?.safeZMm ?? 25, true);
  }

  setZSurface(surface: ZSurface) {
    this.nextZSurface = surface;
  }

  async probeZPlate() {
    const surface = this.selectedZSurface;
    if (!await this.confirmProbe(surface, () => this.canProbeZ && this.selectedZSurface === surface)) return;
    const surfaceLabel = surface === 'spoilboard' ? t('zero.surfaceSpoilboard') : t('zero.surfaceStock');
    if (daemon.isTauri) {
      try {
        await daemon.sendAction({ kind: 'sim_set_z_reference', surface, method: 'motorized_z_plate' });
        if (this.nextZSurface === surface) this.nextZSurface = null;
        ui.toast(t(this.liveMode ? 'confirmMotion.probeLaunched' : 'zero.z0ProbeToast', { surface: surfaceLabel }));
      } catch (err) {
        ui.toast(String(err));
      }
      return;
    }
    this.establishedZSurface = surface;
    this.nextZSurface = null;
    this.zRefTrusted = true;
    this.workZ = 25.0;
    ui.toast(t('zero.z0ProbeToast', { surface: surfaceLabel }));
  }

  async toggleDust() {
    if (this.situation === 'alarm') return;
    const next = !this.dustActive;
    if (daemon.isTauri) {
      try {
        const snap = await daemon.sendAction({ kind: 'sim_toggle_dust', active: next });
        if (snap.live_mode) {
          ui.toast(t(next ? 'trust.dustRelayOnToast' : 'trust.dustRelayOffToast'));
          return;
        }
      } catch (err) {
        ui.toast(String(err));
        return;
      }
    } else {
      this.dustActive = next;
    }
    ui.toast(
      t(next ? 'trust.dustOnToast' : 'trust.dustOffToast', { pin: `OUT${this.dustOutputPin}` }),
    );
  }

  async setLiveSpindleUnlocked(unlocked: boolean) {
    if (unlocked) {
      if (this.situation === 'running' || this.situation === 'paused' || this.in4Stop) return;
      const accepted = await this.confirmUnlockLevel7(
        () =>
          this.liveMode &&
          !this.liveSpindleUnlocked &&
          this.situation !== 'running' &&
          this.situation !== 'paused' &&
          !this.in4Stop,
      );
      if (!accepted) return;
    }
    if (!daemon.isTauri) {
      this.liveSpindleUnlocked = unlocked;
      if (unlocked) {
        this.liveDryRunUnlocked = true;
      } else {
        this.liveOut1Active = false;
        this.liveOutputsDisarmState = 'confirmed_off';
      }
      return;
    }
    try {
      await daemon.sendAction({
        kind: 'live_set_spindle_unlocked',
        unlocked,
        qualification_confirmed: unlocked,
      });
      ui.toast(
        unlocked
          ? 'LEVEL 7 déverrouillé (M15) — broche HSD & sorties autorisées sous supervision.'
          : 'LEVEL 7 reverrouillé — coupure sorties confirmée (OUT = 0x00).',
      );
    } catch (err) {
      ui.toast(String(err));
    }
  }

  async setLiveSpindleRpm(rpm: number) {
    if (!daemon.isTauri || !this.liveMode || !this.liveSpindleUnlocked) return;
    try {
      await daemon.sendAction({ kind: 'live_set_spindle_rpm', rpm: Math.round(rpm) });
      ui.toast(`Consigne broche COM7 confirmée : ${Math.round(rpm)} tr/min.`);
    } catch (err) {
      ui.toast(String(err));
    }
  }

  async toggleManualSpindle() {
    // Coupure manuelle immédiate sans modale (priorité sécurité, simulation ET réel).
    if (this.liveMode) {
      if (this.liveOut1Active) {
        if (daemon.isTauri) {
          try {
            await daemon.sendAction({ kind: 'live_set_spindle', active: false, rpm: null });
            ui.toast(t('trust.spindleOffToast'));
          } catch (err) {
            ui.toast(String(err));
          }
        } else {
          this.liveOut1Active = false;
          ui.toast(t('trust.spindleOffToast'));
        }
        return;
      }
      if (!this.liveSpindleUnlocked || !this.canToggleManualSpindle) return;
      const { accepted, rpm } = await this.confirmSpindleStart(
        () => this.liveMode && this.liveSpindleUnlocked && !this.liveOut1Active && this.canToggleManualSpindle,
      );
      if (!accepted) return;
      if (daemon.isTauri) {
        try {
          await daemon.sendAction({ kind: 'live_set_spindle', active: true, rpm });
          ui.toast(`Broche HSD allumée (OUT1/OUT4, COM7 confirmé ${rpm ?? ''} tr/min).`);
        } catch (err) {
          ui.toast(String(err));
        }
      } else {
        this.liveOut1Active = true;
        this.spindleRpmConfirmed = rpm;
      }
      return;
    }

    if (this.manualSpindleActive) {
      this.manualSpindleActive = false;
      ui.toast(t('trust.spindleOffToast'));
      return;
    }
    if (!this.canToggleManualSpindle) return;
    const { accepted } = await this.confirmSpindleStart(
      () => !this.liveMode && !this.manualSpindleActive && this.canToggleManualSpindle,
    );
    if (!accepted) return;
    this.manualSpindleActive = true;
    if (this.dustAutoWithSpindle && !this.dustActive) {
      this.toggleDust();
    }
    ui.toast(t('trust.spindleOnToast'));
  }

  goToCoordinates(frame: 'work' | 'machine', x: number, y: number, z: number, safeZFirst: boolean) {
    if (this.situation === 'running' || this.situation === 'alarm') return;
    if (daemon.isTauri) {
      const wx = frame === 'work' ? x : x - this.originOffsetX;
      const wy = frame === 'work' ? y : y - this.originOffsetY;
      const wz = frame === 'work' ? z : z - this.originOffsetZ;
      void daemon
        .sendAction({
          kind: 'sim_go_to',
          x_mm: wx,
          y_mm: wy,
          z_mm: wz,
          safe_z_first: safeZFirst,
          speed_mm_s: this.liveMode ? this.jogSpeedMmS : null,
        })
        .then(() =>
          ui.toast(
            t('goto.movedToast', {
              x: x.toFixed(2),
              y: y.toFixed(2),
              z: z.toFixed(2),
              safe: safeZFirst ? ' (Z sécu)' : '',
            }),
          ),
        )
        .catch((err) => ui.toast(String(err)));
      return;
    }
    if (frame === 'work') {
      this.workX = x;
      this.workY = y;
      this.workZ = z;
    } else {
      this.workX = x - this.originOffsetX;
      this.workY = y - this.originOffsetY;
      this.workZ = z - this.originOffsetZ;
    }
    if (this.situation === 'paused') this.joggedDuringPause = true;
    ui.toast(
      t('goto.movedToast', {
        x: x.toFixed(2),
        y: y.toFixed(2),
        z: z.toFixed(2),
        safe: safeZFirst ? ' (Z sécu)' : '',
      }),
    );
  }

  nudge(axis: 'x' | 'y' | 'z', sign: 1 | -1) {
    if (this.situation === 'running' || this.situation === 'alarm' || this.pauseStatus === 'requested') return;
    const delta = this.jogStepMm * sign;
    if (daemon.isTauri) {
      void daemon
        .sendAction({
          kind: 'sim_manual_jog',
          dx_mm: axis === 'x' ? delta : 0,
          dy_mm: axis === 'y' ? delta : 0,
          dz_mm: axis === 'z' ? delta : 0,
        })
        .catch((err) => ui.toast(String(err)));
      return;
    }
    if (axis === 'x') {
      const nextMachine = Math.max(0, Math.min(TABLE_X_MM, this.machineX + delta));
      this.workX = nextMachine - this.originOffsetX;
    } else if (axis === 'y') {
      const nextMachine = Math.max(0, Math.min(TABLE_Y_MM, this.machineY + delta));
      this.workY = nextMachine - this.originOffsetY;
    } else {
      const nextMachine = Math.max(0, Math.min(TABLE_Z_MM, this.machineZ + delta));
      this.workZ = nextMachine - this.originOffsetZ;
    }
    if (this.situation === 'paused') this.joggedDuringPause = true;
  }

  setFeedOverride(pct: number) {
    const clamped = Math.max(25, Math.min(150, pct));
    this.feedOverridePct = clamped;
    if (daemon.isTauri) {
      void daemon.sendAction({ kind: 'sim_set_feed_override', pct: clamped }).catch(() => {});
    }
  }

  async setContourConfig(
    mode: 'legacy' | 'exact_stop' | 'blended',
    maxDeviationMm?: number,
    arcChordToleranceMm?: number,
  ) {
    if (this.situation === 'running' || this.situation === 'paused') {
      ui.toast('Mode de contour verrouillé pendant l’exécution ou la pause.');
      return;
    }
    if (daemon.isTauri) {
      try {
        await daemon.sendAction({
          kind: 'sim_set_contour_config',
          mode,
          max_deviation_mm: maxDeviationMm ?? null,
          arc_chord_tolerance_mm: arcChordToleranceMm ?? null,
        });
      } catch (err) {
        ui.toast(String(err));
      }
    }
  }

  prepareResumeAfterIntervention() {
    if (daemon.isTauri) {
      void daemon
        .sendAction({ kind: 'sim_prepare_reentry' })
        .then(() => ui.toast(t('pause.reentryReadyToast')))
        .catch((err) => ui.toast(String(err)));
      return;
    }
    this.joggedDuringPause = false;
    if (this.loadedJob) {
      this.workX = Math.min(this.loadedJob.sizeXMm * 0.55, 312.45);
      this.workY = Math.min(this.loadedJob.sizeYMm * 0.86, 386.1);
      this.workZ = this.loadedJob.safeZMm;
    }
    ui.toast(t('pause.reentryReadyToast'));
  }

  async dismissInterruptedJournal() {
    if (daemon.isTauri) {
      try {
        await daemon.sendAction({ kind: 'dismiss_interrupted_journal' });
      } catch (err) {
        ui.toast(String(err));
      }
    }
    this.recoveryPlan = null;
    this.recoveryRefusalReason = null;
    this.recoveryJournalFile = null;
    if (this.scenario === 'recovery') {
      this.scenario = this.loadedJob ? 'setup' : 'empty';
    }
    ui.toast('Journal interrompu ignoré — vous pouvez préparer un nouveau départ.');
  }

  async inspectInterruptedJournal() {
    if (daemon.isTauri) {
      try {
        await daemon.sendAction({ kind: 'inspect_interrupted_journal' });
      } catch (err) {
        ui.toast(String(err));
      }
    }
  }

  async completeGuidedRecovery() {
    if (!this.canCompleteGuidedRecovery) return;
    if (this.liveMode) {
      if (
        !(await this.confirmStart(
          () => this.liveMode && this.canCompleteGuidedRecovery,
          true,
        ))
      ) {
        return;
      }
      if (daemon.isTauri) {
        try {
          await daemon.sendAction({
            kind: 'live_start_guided_recovery',
            operator_checks_confirmed: true,
          });
          this.scenario = 'running';
          ui.toast('Reprise guidée à vide (LEVEL 6) lancée : SafeZ → XY → Z reprise.');
        } catch (err) {
          ui.toast(String(err));
        }
      }
      return;
    }
    const job = this.loadedJob;
    const stillSimulated = () => !this.liveMode && this.loadedJob === job;
    const surface = this.loadedJob?.declaredZSurface ?? this.resolvedRequirements.required_z_surface;
    if (daemon.isTauri) {
      try {
        await daemon.sendAction({ kind: 'sim_reset_fault' });
        if (!stillSimulated()) return;
        await daemon.sendAction({ kind: 'sim_home_xy' });
        if (!stillSimulated()) return;
        await daemon.sendAction({ kind: 'sim_set_work_origin', x_mm: this.originOffsetX, y_mm: this.originOffsetY });
        if (!await this.confirmProbe(surface, () => stillSimulated() && this.canProbeZ)) return;
        await daemon.sendAction({ kind: 'sim_set_z_reference', surface, method: 'motorized_z_plate' });
        this.nextZSurface = null;
        if (!stillSimulated()) return;
        await daemon.sendAction({ kind: 'sim_confirm_tool_fixture' });
        this.scenario = 'setup';
        ui.toast(t('recovery.startedToast'));
      } catch (err) {
        ui.toast(String(err));
      }
      return;
    }
    const canRecover = () => stillSimulated() && this.scenario === 'recovery' && this.recoveryReady;
    if (!await this.confirmProbe(surface, canRecover)) return;
    this.xyHomed = true;
    this.xOriginTrusted = true;
    this.yOriginTrusted = true;
    this.zRefTrusted = true;
    this.establishedZSurface = surface;
    this.nextZSurface = null;
    if (!await this.confirmStart(canRecover)) return;
    this.scenario = 'running';
    this.situation = 'running';
    this.executionLifecycle = 'Running';
    if (this.simProgressPct === null) this.simProgressPct = 0.0;
    this.startSimProgressTimer();
    ui.toast(t('recovery.startedToast'));
  }

  async requestStartOrResume() {
    if (!this.canStart) return;
    const wasPaused = this.situation === 'paused';
    if (wasPaused && this.pauseStatus !== 'confirmed') return;
    if (!wasPaused && !await this.confirmStart(() => this.situation === 'ready' && this.canStart)) return;
    if (daemon.isTauri) {
      const kind = wasPaused ? 'sim_resume_job' : 'sim_start_job';
      void daemon
        .sendAction({ kind })
        .then(() => ui.toast(wasPaused ? t('safety.resumeToast') : t('safety.startToast')))
        .catch((err) => ui.toast(String(err)));
      return;
    }
    this.scenario = 'running';
    this.situation = 'running';
    this.executionLifecycle = 'Running';
    this.pauseRequestPending = false;
    if (!wasPaused || this.simProgressPct === null) {
      this.simProgressPct = wasPaused ? this.simProgressPct : 0.0;
    }
    this.workZ = 6.0;
    if (this.dustAutoWithSpindle) this.dustActive = true;
    this.startSimProgressTimer();
    ui.toast(wasPaused ? t('safety.resumeToast') : t('safety.startToast'));
  }

  requestPause() {
    if (this.situation !== 'running' || this.pauseRequestPending) return;
    this.pauseRequestPending = true;
    if (daemon.isTauri) {
      void daemon
        .sendAction({ kind: 'sim_request_pause' })
        .then(() => ui.toast(t('panels.pauseRequestedMsg')))
        .catch((err) => {
          this.pauseRequestPending = false;
          ui.toast(String(err));
        });
      return;
    }
    this.stopSimProgressTimer();
    this.clearSimPauseTimer();
    this.scenario = 'paused';
    this.situation = 'paused';
    this.executionLifecycle = 'PauseRequested';
    this.workZ = this.loadedJob?.safeZMm ?? 24.0;
    ui.toast(t('panels.pauseRequestedMsg'));
    this.simPauseTimer = setTimeout(() => {
      if (this.situation === 'paused' && this.executionLifecycle === 'PauseRequested') {
        this.executionLifecycle = 'PauseConfirmed';
        this.pauseRequestPending = false;
      }
      this.simPauseTimer = null;
    }, 350);
  }

  requestStop() {
    this.stopGeneration++;
    this.finishConfirmation(false);
    const hadManualSpindle = this.manualSpindleActive;
    this.manualSpindleActive = false;
    if (!this.canStop && !hadManualSpindle) return;
    if (!this.liveMode && this.situation !== 'running' && this.situation !== 'paused') {
      if (daemon.isTauri && this.remoteSession.active) {
        void daemon.stopLiveMotion().then(() => ui.toast(t('safety.stopToast'))).catch((err) => ui.toast(String(err)));
      } else if (hadManualSpindle) {
        ui.toast(t('trust.spindleOffToast'));
      }
      return;
    }
    if (daemon.isTauri && this.liveMode) {
      // Cancel local jog timers/lease WITHOUT sending a redundant `stopLiveMotion` (`AUD-101`):
      // one operator click must emit strictly ONE IPC stop command!
      this.stopContinuousJog(false);
      if (this.situation === 'running' || this.situation === 'paused') {
        void daemon
          .sendAction({ kind: 'sim_abort_job' })
          .then(() => ui.toast('Abandon propre envoyé : 0x78 + dégagement Z sécurité + désarmement (OUT = 0x00).'))
          .catch((err) => ui.toast(String(err)));
      } else {
        void daemon
          .stopLiveMotion()
          .then(() => ui.toast('Arrêt contrôlé (0x78) envoyé au contrôleur ShopBot V2xx.'))
          .catch((err) => ui.toast(String(err)));
      }
      return;
    }
    if (daemon.isTauri) {
      void daemon
        .sendAction({ kind: 'sim_abort_job' })
        .then(() => ui.toast(t('safety.stopToast')))
        .catch((err) => ui.toast(String(err)));
      return;
    }
    this.stopSimProgressTimer();
    this.clearSimPauseTimer();
    this.pauseRequestPending = false;
    this.scenario = 'setup';
    this.situation = 'ready';
    this.executionLifecycle = 'Idle';
    this.simProgressPct = null;
    this.joggedDuringPause = false;
    this.workZ = this.loadedJob?.safeZMm ?? 25.0;
    ui.toast(t('safety.stopToast'));
  }

  injectFault(fault: 'disconnect' | 'in4') {
    if (!daemon.isTauri) {
      this.selectScenario(fault === 'in4' ? 'alarm' : 'recovery');
      return;
    }
    void daemon
      .sendAction({ kind: 'sim_inject_fault', fault })
      .then(() => ui.toast(`Panne injectée (${fault}) — sera déclenchée au prochain pas`))
      .catch((err) => ui.toast(String(err)));
  }

  resetAlarm() {
    if (daemon.isTauri) {
      void daemon.sendAction({ kind: 'sim_reset_fault' });
      this.scenario = 'setup';
      return;
    }
    this.selectScenario('setup');
  }

  stopJogOnBlur() {
    if (this.situation === 'running' || this.situation === 'paused') {
      return;
    }
    if (this.jogActiveAxis || this.continuousTimer !== null) {
      this.stopContinuousJog();
      ui.toast(t('safety.blurToast'));
    }
  }

  formatCoord(mm: number): string {
    const value = ui.units === 'in' ? mm / 25.4 : mm;
    const digits = ui.units === 'in' ? 3 : 2;
    return value.toLocaleString(undefined, {
      minimumFractionDigits: digits,
      maximumFractionDigits: digits,
    });
  }

  unitLabel(): string {
    return ui.units === 'in' ? 'in' : 'mm';
  }

  async startRemoteSession(ttlSecs: number, locale: 'fr' | 'en', address?: string) {
    this.remoteBusy = true;
    this.remoteError = null;
    try {
      if (daemon.isTauri) {
        const res = await daemon.startRemoteSession(ttlSecs, locale, ui.units, address);
        this.remoteSession = res.status;
        this.remoteOneTimePassword = res.oneTimePassword;
        ui.toast(
          locale === 'fr'
            ? 'Session mobile Wi-Fi ouverte (liaison chiffrée TLS).'
            : 'Wi-Fi mobile session started (encrypted TLS link).',
        );
        return;
      }
      const now = Date.now();
      this.remoteOneTimePassword = 'MOCK-' + crypto.getRandomValues(new Uint32Array(1))[0].toString(16).padStart(8, '0');
      this.remoteSession = {
        active: true,
        listen_port: 8443,
        listen_urls: ['https://192.168.1.42:8443'],
        started_at_epoch_ms: now,
        expires_at_epoch_ms: now + ttlSecs * 1000,
        remaining_secs: ttlSecs,
        locale,
        display_units: ui.units,
        tls_ca_fingerprint_sha256: 'A1:B2:C3:D4:E5:F6:07:18:29:3A:4B:5C:6D:7E:8F:90',
        tls_leaf_fingerprint_sha256: '11:22:33:44:55:66:77:88:99:AA:BB:CC:DD:EE:FF:00',
        connected_client: null,
        active_controller: 'desktop',
      };
    } catch (err) {
      this.remoteError = String(err);
      ui.toast(String(err));
    } finally {
      this.remoteBusy = false;
    }
  }

  async stopRemoteSession(locale: 'fr' | 'en') {
    this.remoteBusy = true;
    this.remoteError = null;
    try {
      if (daemon.isTauri) {
        await daemon.stopRemoteSession();
      } else {
        this.remoteSession = {
          ...this.remoteSession,
          active: false,
          listen_port: null,
          listen_urls: [],
          expires_at_epoch_ms: null,
          remaining_secs: 0,
          connected_client: null,
          active_controller: 'desktop',
        };
      }
      this.remoteOneTimePassword = null;
      ui.toast(
        locale === 'fr'
          ? 'Session mobile fermée et identifiants invalidés.'
          : 'Mobile session closed and credentials invalidated.',
      );
    } catch (err) {
      this.remoteError = String(err);
      ui.toast(String(err));
    } finally {
      this.remoteBusy = false;
    }
  }

  async revokeRemoteClient(locale: 'fr' | 'en') {
    this.remoteBusy = true;
    this.remoteError = null;
    try {
      if (daemon.isTauri) {
        await daemon.revokeRemoteClient();
      } else {
        this.remoteSession = {
          ...this.remoteSession,
          active: false, listen_port: null, listen_urls: [], expires_at_epoch_ms: null, remaining_secs: 0,
          connected_client: null,
          active_controller: 'desktop',
        };
      }
      this.remoteOneTimePassword = null;
      ui.toast(
        locale === 'fr'
          ? 'Appareil mobile révoqué — le poste principal a repris la main.'
          : 'Mobile device revoked — desktop regained control.',
      );
    } catch (err) {
      this.remoteError = String(err);
      ui.toast(String(err));
    } finally {
      this.remoteBusy = false;
    }
  }

  async downloadRemoteCaCert() {
    this.remoteError = null;
    try {
      let pem = '-----BEGIN CERTIFICATE-----\nMOCK-FABSBP-WORKSHOP-CA\n-----END CERTIFICATE-----\n';
      if (daemon.isTauri) {
        const res = await daemon.exportRemoteCaCert();
        pem = res.pem;
      }
      if (typeof document !== 'undefined') {
        const blob = new Blob([pem], { type: 'application/x-pem-file' });
        const url = URL.createObjectURL(blob);
        const a = document.createElement('a');
        a.href = url;
        a.download = 'fabsbp-workshop-ca.pem';
        a.click();
        URL.revokeObjectURL(url);
      }
    } catch (err) {
      this.remoteError = String(err);
      ui.toast(String(err));
    }
  }
}

export const mock = new MockMachine();
