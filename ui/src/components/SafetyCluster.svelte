<script lang="ts">
  // Îlot d'arrêts asymétriques (>= 40 px) et démarrage armé.
  // Règle controller-ux-ui : Pause et Stop/Abandon sont toujours accessibles
  // en un clic sans modale de confirmation ; Démarrer perd le focus après clic
  // pour éviter toute réactivation involontaire par Espace/Entrée.
  import { OctagonX, Pause, Play } from '@lucide/svelte';
  import { mock } from '../lib/mockMachine.svelte';
  import { t } from '../lib/i18n.svelte';
  import { tip } from '../lib/tip';

  let { layout = 'stacked' }: { layout?: 'stacked' | 'inline' } = $props();

  const startLabel = $derived(mock.situation === 'paused' ? t('safety.resume') : t('safety.start'));
  const startBlockedReason = $derived(
    mock.situation === 'alarm'
      ? t('safety.startBlockedAlarm')
      : !mock.xyHomed || !mock.xyOriginTrusted || !mock.zRefTrusted
        ? t('safety.startBlockedSetup')
        : null,
  );

  function onStart(e: MouseEvent) {
    (e.currentTarget as HTMLButtonElement).blur();
    mock.requestStartOrResume();
  }
</script>

<div class="cluster" class:inline={layout === 'inline'}>
  <div class="stops">
    <button
      class="btn safety-pause"
      type="button"
      disabled={!mock.canPause}
      use:tip={t('safety.pauseTip')}
      onclick={() => mock.requestPause()}
    >
      <Pause size={16} />
      {t('safety.pause')}
    </button>
    <button
      class="btn safety-stop"
      type="button"
      disabled={!mock.canStop}
      use:tip={t('safety.stopTip')}
      onclick={() => mock.requestStop()}
    >
      <OctagonX size={16} />
      {t('safety.stop')}
    </button>
  </div>

  <button
    class="btn primary safety-start"
    type="button"
    disabled={!mock.canStart}
    use:tip={startBlockedReason ?? t('safety.startTip')}
    onclick={onStart}
  >
    <Play size={16} />
    {startLabel}
  </button>

  {#if layout === 'stacked'}
    <p class="note">{startBlockedReason ?? t('safety.estopNote')}</p>
  {/if}
</div>

<style>
  .cluster {
    display: grid;
    gap: var(--s2);
  }

  .cluster.inline {
    display: flex;
    align-items: center;
    gap: var(--s2);
  }

  .stops {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: var(--s2);
  }

  .cluster.inline .stops {
    display: flex;
    gap: var(--s2);
  }

  .note {
    margin: 0;
    font-size: var(--fs-xs);
    color: var(--text-muted);
    line-height: 1.35;
  }
</style>
