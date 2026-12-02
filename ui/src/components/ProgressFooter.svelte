<script lang="ts">
  // Bandeau de progression issu du plan d'exécution (jamais du nombre de lignes).
  // Affiche l'opération courante, le pourcentage, les temps (tabular-nums) et
  // la surcharge d'avance conditionnelle (explicitement marquée M4.2).
  import { Minus, Plus, RotateCcw } from '@lucide/svelte';
  import { mock } from '../lib/mockMachine.svelte';
  import { t } from '../lib/i18n.svelte';
  import { tip } from '../lib/tip';

  function stepFeed(delta: number) {
    mock.setFeedOverride(mock.feedOverridePct + delta);
  }
</script>

<div class="progress-bar">
  <div class="left">
    <div class="meta">
      <span class="op">{mock.etaSnapshot?.current_operation ?? t('panels.progressOp')}</span>
      <span class="pct tabular">{mock.progressPct.toFixed(1)} %</span>
    </div>
    <div class="track" role="progressbar" aria-valuenow={mock.progressPct} aria-valuemin={0} aria-valuemax={100} aria-label={t('panels.progressOp')}>
      <div class="fill" class:paused={mock.situation === 'paused'} class:alarm={mock.situation === 'alarm'} style:width={`${mock.progressPct}%`}></div>
    </div>
  </div>

  <div class="times tabular">
    <div class="tpair">
      <span class="tlbl">{t('panels.progressElapsed')}</span>
      <span class="tval">{mock.elapsedFormatted}</span>
    </div>
    <div class="tpair">
      <span class="tlbl">{t('panels.progressRemaining')}</span>
      <span class="tval">{mock.remainingFormatted}</span>
    </div>
    {#if mock.feedOverridePct !== 100}
      <div class="tpair">
        <span class="tlbl">Prévu 100%</span>
        <span class="tval">{mock.plannedFormatted}</span>
      </div>
    {/if}
    {#if mock.situation === 'paused'}
      <div class="tpair warn">
        <span class="tlbl">{t('panels.progressPaused')}</span>
        <span class="tval">HOLD</span>
      </div>
    {/if}
  </div>

  <div class="feed" use:tip={t('panels.feedTip')}>
    <span class="flbl">{t('panels.feedOverride')}</span>
    <div class="fctrl">
      <button class="btn icon" type="button" aria-label="-10 %" onclick={() => stepFeed(-10)}><Minus size={12} /></button>
      <span class="fval tabular">{mock.feedOverridePct} %</span>
      <button class="btn icon" type="button" aria-label="+10 %" onclick={() => stepFeed(10)}><Plus size={12} /></button>
      <button class="btn quiet" type="button" onclick={() => mock.setFeedOverride(100)}><RotateCcw size={12} />{t('panels.feedReset')}</button>
    </div>
  </div>
</div>

<style>
  .progress-bar {
    display: flex;
    align-items: center;
    gap: var(--s4);
    padding: var(--s2) var(--s3);
    background: var(--bg-panel);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
  }

  .left {
    flex: 1;
    min-width: 180px;
    display: grid;
    gap: 5px;
  }

  .meta {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
    gap: var(--s2);
  }

  .op {
    font-size: var(--fs-sm);
    font-weight: 500;
    color: var(--text-primary);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .pct {
    font-size: var(--fs-sm);
    font-weight: 600;
    color: var(--text-primary);
  }

  .track {
    height: 6px;
    border-radius: 3px;
    background: var(--track);
    overflow: hidden;
  }

  .fill {
    height: 100%;
    background: var(--success);
    transition: width 160ms ease;
  }

  .fill.paused {
    background: var(--warning);
  }

  .fill.alarm {
    background: var(--danger);
  }

  .times {
    display: flex;
    align-items: center;
    gap: var(--s3);
    padding-left: var(--s3);
    border-left: 1px solid var(--border);
  }

  .tpair {
    display: grid;
    gap: 1px;
  }

  .tlbl {
    font-size: var(--fs-xs);
    color: var(--text-muted);
  }

  .tval {
    font-size: var(--fs-md);
    font-weight: 600;
    color: var(--text-primary);
  }

  .tpair.warn .tval {
    color: var(--warning);
  }

  .feed {
    display: grid;
    gap: 3px;
    padding-left: var(--s3);
    border-left: 1px solid var(--border);
  }

  .flbl {
    font-size: var(--fs-xs);
    color: var(--text-muted);
  }

  .fctrl {
    display: flex;
    align-items: center;
    gap: 4px;
  }

  .fval {
    min-width: 44px;
    text-align: center;
    font-size: var(--fs-sm);
    font-weight: 600;
  }
</style>
