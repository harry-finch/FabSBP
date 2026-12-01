// État simulé hors machine (LEVEL 0) pour la maquette complète M7B (Variante A).
// Dimensions réelles confirmées par l'opérateur : X = 600 mm, Y = 1200 mm, Z = 152.4 mm.
// Respecte la séparation des 5 domaines d'état FabSBP.

import { ui } from './ui.svelte';
import { t } from './i18n.svelte';

export const TABLE_X_MM = 600;
export const TABLE_Y_MM = 1200;
export const TABLE_Z_MM = 152.4;

export type ScenarioId = 'empty' | 'profile' | 'setup' | 'running' | 'paused' | 'recovery' | 'alarm';
export type SimSituation = 'idle' | 'ready' | 'running' | 'paused' | 'alarm';
export type TelemetryMode = 'estimated' | 'measured';
export type ZSurface = 'stock_top' | 'spoilboard';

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
    id: 'tr9',
    name: 'tr9.sbp',
    sizeXMm: 567,
    sizeYMm: 449,
    thicknessMm: 18,
    safeZMm: 24,
    declaredZSurface: 'spoilboard',
    events: 2944,
    arcs: 72,
    durationStr: '09:49',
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
    durationStr: '02:14',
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
    durationStr: '04:35',
  },
];

class MockMachine {
  scenario = $state<ScenarioId>('setup');
  situation = $state<SimSituation>('ready');
  telemetryMode = $state<TelemetryMode>('estimated');
  expertMode = $state(false);

  // Programme chargé (null en scénario 'empty').
  loadedJob = $state<WorkshopJob | null>(WORKSHOP_JOBS[0]);

  // Confiance physique granulaire (XY Home, X0, Y0, Z0 + surface Z0).
  xyHomed = $state(true);
  xOriginTrusted = $state(true);
  yOriginTrusted = $state(true);
  zRefTrusted = $state(true);
  establishedZSurface = $state<ZSurface>('spoilboard');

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

  // Pause & intervention manuelle (scénario 5).
  joggedDuringPause = $state(false);

  // Reprise guidée (scénario 6).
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

  // Vérification de cohérence Z0 établi vs Z déclaré par le fichier .sbp.
  zSurfaceMismatch = $derived(
    this.loadedJob !== null && this.zRefTrusted && this.establishedZSurface !== this.loadedJob.declaredZSurface,
  );

  progressPct = $derived(
    this.scenario === 'running' || this.scenario === 'paused' || this.scenario === 'recovery' || this.scenario === 'alarm'
      ? 64.2
      : 0,
  );

  spindleRunning = $derived(this.situation === 'running');
  feedOverridePct = $state(100);
  jogStepMm = $state(10);
  jogActiveAxis = $state<string | null>(null);

  canStart = $derived(
    this.loadedJob !== null &&
      (this.situation === 'ready' || this.situation === 'paused') &&
      this.xyHomed &&
      this.xOriginTrusted &&
      this.yOriginTrusted &&
      this.zRefTrusted &&
      !this.zSurfaceMismatch &&
      !this.joggedDuringPause &&
      (this.scenario !== 'recovery' || this.recoveryReady),
  );

  canPause = $derived(this.situation === 'running');
  canStop = $derived(this.situation === 'running' || this.situation === 'paused');

  selectScenario(next: ScenarioId) {
    this.scenario = next;
    this.joggedDuringPause = false;
    if (next === 'empty') {
      this.loadedJob = null;
      this.situation = 'idle';
      this.dustActive = false;
      return;
    }

    if (!this.loadedJob) {
      this.loadedJob = WORKSHOP_JOBS[0];
    }

    if (next === 'profile') {
      this.situation = 'ready';
      return;
    }

    if (next === 'setup') {
      this.situation = 'ready';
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
      this.xyHomed = true;
      this.xOriginTrusted = true;
      this.yOriginTrusted = true;
      this.zRefTrusted = true;
      this.establishedZSurface = this.loadedJob.declaredZSurface;
      this.workX = Math.min(this.loadedJob.sizeXMm * 0.55, 312.45);
      this.workY = Math.min(this.loadedJob.sizeYMm * 0.86, 386.10);
      this.workZ = 6.0;
      this.dustActive = true;
      return;
    }

    if (next === 'paused') {
      this.situation = 'paused';
      this.xyHomed = true;
      this.xOriginTrusted = true;
      this.yOriginTrusted = true;
      this.zRefTrusted = true;
      this.establishedZSurface = this.loadedJob.declaredZSurface;
      this.workX = Math.min(this.loadedJob.sizeXMm * 0.55, 312.45);
      this.workY = Math.min(this.loadedJob.sizeYMm * 0.86, 386.10);
      this.workZ = this.loadedJob.safeZMm;
      return;
    }

    if (next === 'recovery') {
      this.situation = 'paused';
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
      this.xOriginTrusted = false;
      this.yOriginTrusted = false;
      this.zRefTrusted = false;
      this.dustActive = false;
    }
  }

  loadJob(job: WorkshopJob) {
    this.loadedJob = job;
    this.scenario = 'setup';
    this.situation = 'ready';
    this.workX = 0;
    this.workY = 0;
    this.workZ = job.safeZMm;
    ui.toast(t('empty.loadedToast', { file: job.name }));
  }

  homeXY() {
    if (this.situation === 'running') return;
    this.xyHomed = true;
    this.workX = -this.originOffsetX;
    this.workY = -this.originOffsetY;
    ui.toast(t('zero.homeToast'));
  }

  setManualZero(axis: 'x' | 'y' | 'z') {
    if (this.situation === 'running') return;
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
      this.originOffsetZ = Math.max(0, Math.min(TABLE_Z_MM, this.machineZ));
      this.workZ = 0;
      this.zRefTrusted = true;
      const surfaceLabel =
        this.establishedZSurface === 'spoilboard' ? t('zero.surfaceSpoilboard') : t('zero.surfaceStock');
      ui.toast(t('zero.z0ManualToast', { surface: surfaceLabel }));
    }
  }

  setZSurface(surface: ZSurface) {
    this.establishedZSurface = surface;
  }

  probeZPlate() {
    if (this.situation === 'running') return;
    this.zRefTrusted = true;
    this.workZ = 25.0;
    const surfaceLabel =
      this.establishedZSurface === 'spoilboard' ? t('zero.surfaceSpoilboard') : t('zero.surfaceStock');
    ui.toast(t('zero.z0ProbeToast', { surface: surfaceLabel }));
  }

  toggleDust() {
    if (this.situation === 'alarm') return;
    this.dustActive = !this.dustActive;
    ui.toast(
      this.dustActive
        ? t('trust.dustOnToast', { pin: `OUT${this.dustOutputPin}` })
        : t('trust.dustOffToast', { pin: `OUT${this.dustOutputPin}` }),
    );
  }

  goToCoordinates(frame: 'work' | 'machine', x: number, y: number, z: number, safeZFirst: boolean) {
    if (this.situation === 'running' || this.situation === 'alarm') return;
    if (frame === 'work') {
      this.workX = x;
      this.workY = y;
      this.workZ = z;
    } else {
      this.workX = x - this.originOffsetX;
      this.workY = y - this.originOffsetY;
      this.workZ = z - this.originOffsetZ;
    }
    if (this.situation === 'paused') {
      this.joggedDuringPause = true;
    }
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
    if (this.situation === 'running' || this.situation === 'alarm') return;
    const delta = this.jogStepMm * sign;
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
    if (this.situation === 'paused') {
      this.joggedDuringPause = true;
    }
  }

  prepareResumeAfterIntervention() {
    this.joggedDuringPause = false;
    if (this.loadedJob) {
      this.workX = Math.min(this.loadedJob.sizeXMm * 0.55, 312.45);
      this.workY = Math.min(this.loadedJob.sizeYMm * 0.86, 386.10);
      this.workZ = this.loadedJob.safeZMm;
    }
    ui.toast(t('pause.reentryReadyToast'));
  }

  completeGuidedRecovery() {
    if (!this.recoveryReady) return;
    this.xyHomed = true;
    this.xOriginTrusted = true;
    this.yOriginTrusted = true;
    this.zRefTrusted = true;
    if (this.loadedJob) {
      this.establishedZSurface = this.loadedJob.declaredZSurface;
    }
    this.scenario = 'running';
    this.situation = 'running';
    ui.toast(t('recovery.startedToast'));
  }

  requestStartOrResume() {
    if (!this.canStart) return;
    const wasPaused = this.situation === 'paused';
    this.scenario = 'running';
    this.situation = 'running';
    this.workZ = 6.0;
    if (this.dustAutoWithSpindle) this.dustActive = true;
    ui.toast(wasPaused ? t('safety.resumeToast') : t('safety.startToast'));
  }

  requestPause() {
    if (this.situation !== 'running') return;
    this.scenario = 'paused';
    this.situation = 'paused';
    this.workZ = this.loadedJob?.safeZMm ?? 24.0;
    ui.toast(t('safety.pauseToast'));
  }

  requestStop() {
    if (!this.canStop) return;
    this.scenario = 'setup';
    this.situation = 'ready';
    this.joggedDuringPause = false;
    this.workZ = this.loadedJob?.safeZMm ?? 25.0;
    ui.toast(t('safety.stopToast'));
  }

  stopJogOnBlur() {
    if (this.jogActiveAxis) {
      this.jogActiveAxis = null;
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
}

export const mock = new MockMachine();
