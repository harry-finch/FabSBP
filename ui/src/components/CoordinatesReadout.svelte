<script lang="ts">
  // Affichage des coordonnées Travail (pièce) et Machine (portique) en
  // tabular-nums, avec étiquetage honnête Position estimée (plan) vs mesurée.
  import { Compass, Radio } from '@lucide/svelte';
  import { daemon } from '../lib/daemonClient.svelte';
  import { mock } from '../lib/mockMachine.svelte';
  import { t } from '../lib/i18n.svelte';
  import { tip } from '../lib/tip';

  let { layout = 'stacked' }: { layout?: 'stacked' | 'ribbon' } = $props();

  const provenanceLabel = $derived.by(() => {
    if (!daemon.isTauri) {
      return mock.telemetryMode === 'measured'
        ? t('coords.positionMeasured')
        : t('coords.positionEstimated');
    }
    switch (mock.positionProvenance) {
      case 'controller_st50':
        return 'Compteur V2xx (ST50)';
      case 'queue_projected':
        return 'Position projetée (file ACK6)';
      case 'simulated':
        return 'Position simulée (hors machine)';
      default:
        return 'Position inconnue';
    }
  });
</script>

<div class="coords" class:ribbon={layout === 'ribbon'}>
  <div class="group work" use:tip={t('coords.workTip')}>
    <span class="gtitle">{t('coords.work')}</span>
    <div class="axes">
      <div class="axis">
        <span class="ax">X</span>
        <span class="val tabular">{mock.formatCoord(mock.workX)}</span>
      </div>
      <div class="axis">
        <span class="ax">Y</span>
        <span class="val tabular">{mock.formatCoord(mock.workY)}</span>
      </div>
      <div class="axis">
        <span class="ax">Z</span>
        <span class="val tabular">{mock.formatCoord(mock.workZ)}</span>
      </div>
      <span class="unit">{mock.unitLabel()}</span>
    </div>
  </div>

  <div class="group machine" use:tip={t('coords.machineTip')}>
    <span class="gtitle">{t('coords.machine')}</span>
    <div class="axes">
      <div class="axis">
        <span class="ax">X</span>
        <span class="val tabular">{mock.formatCoord(mock.machineX)}</span>
      </div>
      <div class="axis">
        <span class="ax">Y</span>
        <span class="val tabular">{mock.formatCoord(mock.machineY)}</span>
      </div>
      <div class="axis">
        <span class="ax">Z</span>
        <span class="val tabular">{mock.formatCoord(mock.machineZ)}</span>
      </div>
      <span class="unit">{mock.unitLabel()}</span>
    </div>
  </div>

  <div
    class="source-pill"
    class:measured={mock.telemetryMode === 'measured'}
    use:tip={mock.telemetryMode === 'measured'
      ? t('coords.positionHintMeasured')
      : t('coords.positionHintEstimated')}
  >
    {#if mock.telemetryMode === 'measured'}
      <Radio size={12} />
      <span>{provenanceLabel}</span>
    {:else}
      <Compass size={12} />
      <span>{provenanceLabel}</span>
    {/if}
  </div>
</div>

<style>
  .coords {
    display: grid;
    gap: var(--s2);
  }

  .coords.ribbon {
    display: flex;
    align-items: center;
    gap: var(--s3);
    min-width: 0;
  }

  .group {
    display: grid;
    gap: 3px;
  }

  .gtitle {
    font-size: var(--fs-xs);
    color: var(--text-section);
    text-transform: uppercase;
    letter-spacing: 0.04em;
    font-weight: 600;
  }

  .axes {
    display: flex;
    align-items: baseline;
    gap: var(--s2);
  }

  .axis {
    display: inline-flex;
    align-items: baseline;
    gap: 4px;
    background: var(--bg-control);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    padding: 3px 7px;
  }

  .work .val {
    font-size: var(--fs-lg);
    font-weight: 600;
    color: var(--text-primary);
    min-width: 56px;
    text-align: right;
  }

  .machine .val {
    font-size: var(--fs-sm);
    font-weight: 500;
    color: var(--text-secondary);
    min-width: 50px;
    text-align: right;
  }

  .ax {
    font-size: var(--fs-xs);
    font-weight: 700;
    color: var(--text-muted);
  }

  .unit {
    font-size: var(--fs-xs);
    color: var(--text-muted);
  }

  .source-pill {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    width: fit-content;
    padding: 2px 7px;
    border-radius: var(--radius);
    background: var(--warning-tint);
    border: 1px solid var(--warning-border);
    color: var(--warning);
    font-size: var(--fs-xs);
    font-weight: 500;
    white-space: nowrap;
  }

  .source-pill.measured {
    background: var(--info-tint);
    border-color: var(--border-strong);
    color: var(--info);
  }
</style>
