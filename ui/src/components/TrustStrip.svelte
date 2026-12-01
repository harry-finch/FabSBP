<script lang="ts">
  // Pastilles de confiance physique séparées (XY Home, Origine XY, Référence Z)
  // et état de la broche HSD. Ne jamais fusionner XY et Z en un seul indicateur,
  // et ne jamais utiliser la couleur seule (toujours icône + libellé explicite).
  import { AlertTriangle, CheckCircle2, CircleDashed, Fan, Power } from '@lucide/svelte';
  import { mock } from '../lib/mockMachine.svelte';
  import { t } from '../lib/i18n.svelte';
  import { tip } from '../lib/tip';

  let { compact = false }: { compact?: boolean } = $props();
</script>

<div class="trust" class:compact>
  <span class="pill" class:ok={mock.xyHomed} class:warn={!mock.xyHomed} use:tip={t('trust.xyHomeTip')}>
    {#if mock.xyHomed}<CheckCircle2 size={12} />{:else}<AlertTriangle size={12} />{/if}
    <span>{mock.xyHomed ? t('trust.xyHomed') : t('trust.xyUnhomed')}</span>
  </span>

  <span class="pill" class:ok={mock.xyOriginTrusted} class:warn={!mock.xyOriginTrusted} use:tip={t('trust.xyOriginTip')}>
    {#if mock.xyOriginTrusted}<CheckCircle2 size={12} />{:else}<CircleDashed size={12} />{/if}
    <span>{mock.xyOriginTrusted ? t('trust.xyOriginOk') : t('trust.xyOriginTodo')}</span>
  </span>

  <span class="pill" class:ok={mock.zRefTrusted} class:bad={!mock.zRefTrusted} use:tip={t('trust.zRefTip')}>
    {#if mock.zRefTrusted}<CheckCircle2 size={12} />{:else}<AlertTriangle size={12} />{/if}
    <span>{mock.zRefTrusted ? t('trust.zRefOk') : t('trust.zRefInvalid')}</span>
  </span>

  <span class="pill" class:info={mock.spindleRunning} use:tip={t('trust.spindleTip')}>
    {#if mock.spindleRunning}<Fan size={12} />{:else}<Power size={12} />{/if}
    <span>{mock.spindleRunning ? t('trust.spindleOn') : t('trust.spindleOff')}</span>
  </span>

  {#if !compact}
    <span class="pill muted">
      <CircleDashed size={12} />
      <span>{t('trust.dustOff')}</span>
    </span>
  {/if}
</div>

<style>
  .trust {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }

  .trust.compact {
    gap: 5px;
  }

  .pill {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 3px 7px;
    border-radius: var(--radius);
    border: 1px solid var(--border);
    background: var(--neutral-tint);
    color: var(--text-secondary);
    font-size: var(--fs-xs);
    font-weight: 500;
    white-space: nowrap;
  }

  .pill.ok {
    background: var(--success-tint);
    border-color: var(--success-border);
    color: var(--success);
  }

  .pill.warn {
    background: var(--warning-tint);
    border-color: var(--warning-border);
    color: var(--warning);
  }

  .pill.bad {
    background: var(--danger-tint);
    border-color: var(--danger-border);
    color: var(--danger-text);
  }

  .pill.info {
    background: var(--info-tint);
    border-color: var(--border-strong);
    color: var(--info);
  }

  .pill.muted {
    color: var(--text-muted);
  }
</style>
