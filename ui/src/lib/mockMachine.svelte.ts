// État simulé hors machine (LEVEL 0) pour la maquette M7B.
// Respecte la séparation des 5 domaines d'état FabSBP (ProgramState,
// ControllerState, MachineState, JobSetupState, ExecutionState) et reprend
// les valeurs réelles issues de M1/M5 (ShopBot PRS 96x48 + tr9.sbp).

import { ui } from './ui.svelte';
import { t } from './i18n.svelte';

export type LayoutVariant = 'A' | 'B';
export type SimSituation = 'ready' | 'running' | 'paused' | 'alarm';
export type TelemetryMode = 'estimated' | 'measured';

class MockMachine {
  variant = $state<LayoutVariant>('A');
  situation = $state<SimSituation>('running');
  telemetryMode = $state<TelemetryMode>('estimated');
  expertMode = $state(false);
  variantBTab = $state<'prepare' | 'jog' | 'diag'>('prepare');

  // MachineState (confiance physique granulaire XY / Z).
  xyHomed = $state(true);
  xyOriginTrusted = $state(true);
  zRefTrusted = $state(true);

  // Coordonnées en mm (modèle interne toujours en mm).
  workX = $state(312.45);
  workY = $state(248.10);
  workZ = $state(6.00);

  // Décalage origine travail dans le repère machine (mm).
  originOffsetX = 180.0;
  originOffsetY = 140.0;
  originOffsetZ = 22.0;

  machineX = $derived(this.workX + this.originOffsetX);
  machineY = $derived(this.workY + this.originOffsetY);
  machineZ = $derived(this.workZ + this.originOffsetZ);

  // Exécution simulée (tr9.sbp réel).
  progressPct = $derived(
    this.situation === 'ready' ? 0 : this.situation === 'alarm' ? 64.2 : 64.2,
  );
  spindleRunning = $derived(this.situation === 'running');
  feedOverridePct = $state(100);
  jogStepMm = $state(10);
  jogActiveAxis = $state<string | null>(null);

  canStart = $derived(
    (this.situation === 'ready' || this.situation === 'paused') &&
      this.xyHomed &&
      this.xyOriginTrusted &&
      this.zRefTrusted,
  );

  canPause = $derived(this.situation === 'running');
  canStop = $derived(this.situation === 'running' || this.situation === 'paused');

  setSituation(next: SimSituation) {
    this.situation = next;
    if (next === 'alarm') {
      this.zRefTrusted = false;
      this.xyOriginTrusted = false;
    } else if (next === 'ready') {
      this.xyHomed = true;
      this.xyOriginTrusted = true;
      this.zRefTrusted = true;
      this.workX = 0;
      this.workY = 0;
      this.workZ = 25;
    } else {
      this.xyHomed = true;
      this.xyOriginTrusted = true;
      this.zRefTrusted = true;
      this.workX = 312.45;
      this.workY = 248.10;
      this.workZ = next === 'paused' ? 24.0 : 6.0;
    }
  }

  requestStartOrResume() {
    if (!this.canStart) return;
    const wasPaused = this.situation === 'paused';
    this.situation = 'running';
    this.workZ = 6.0;
    ui.toast(wasPaused ? t('safety.resumeToast') : t('safety.startToast'));
  }

  requestPause() {
    if (this.situation !== 'running') return;
    this.situation = 'paused';
    this.workZ = 24.0;
    ui.toast(t('safety.pauseToast'));
  }

  requestStop() {
    if (!this.canStop) return;
    this.situation = 'ready';
    this.workZ = 25.0;
    ui.toast(t('safety.stopToast'));
  }

  nudge(axis: 'x' | 'y' | 'z', sign: 1 | -1) {
    if (this.situation === 'running' || this.situation === 'alarm') return;
    const delta = this.jogStepMm * sign;
    if (axis === 'x') this.workX = Math.max(-12, Math.min(2200, this.workX + delta));
    if (axis === 'y') this.workY = Math.max(-12, Math.min(1050, this.workY + delta));
    if (axis === 'z') this.workZ = Math.max(-20, Math.min(130, this.workZ + delta));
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
