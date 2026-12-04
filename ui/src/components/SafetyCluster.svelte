<script lang="ts">
  // Îlot d'arrêts asymétriques (>= 40 px) et démarrage armé (`R-038`, `R-039`).
  // Pause et Stop/Abandon restent toujours au même emplacement fixe en un clic sans modale.
  // Près de Démarrer : rappel court du motif prioritaire (ex. « Z0 à revoir ») et accès direct
  // aux autres motifs distincts (« Voir les N autres blocages »).
  import { AlertTriangle, ChevronDown, ChevronUp, OctagonX, Pause, Play, ShieldAlert } from '@lucide/svelte';
  import { mock } from '../lib/mockMachine.svelte';
  import { panelPrefs } from '../lib/panelPrefs.svelte';
  import { t } from '../lib/i18n.svelte';
  import { tip } from '../lib/tip';

  let showLocalList = $state(false);

  const startLabel = $derived(mock.situation === 'paused' ? t('safety.resume') : t('safety.start'));
  const blockers = $derived(mock.blockingIssues);
  const primaryBlocker = $derived(blockers.length > 0 ? blockers[0] : null);
  const otherCount = $derived(Math.max(0, blockers.length - 1));
  const hasGuideVisible = $derived(
    !mock.expertMode && mock.loadedJob !== null && mock.situation !== 'running' && mock.situation !== 'paused',
  );

  const otherBlockersLabel = $derived.by(() => {
    if (otherCount <= 0) return '';
    if (otherCount === 1) return t('blockers.otherOne');
    return t('blockers.otherMany', { n: otherCount });
  });

  $effect(() => {
    if (blockers.length <= 1 && showLocalList) {
      showLocalList = false;
    }
  });

  function onStart(e: MouseEvent) {
    (e.currentTarget as HTMLButtonElement).blur();
    mock.requestStartOrResume();
  }

  function onPrimaryReminderClick() {
    if (!primaryBlocker) return;
    if (primaryBlocker.secondaryTarget) {
      mock.revealTarget(primaryBlocker.secondaryTarget);
      if (hasGuideVisible) panelPrefs.guideExpanded = true;
      return;
    }
    if (
      primaryBlocker.target === 'z_reference' ||
      primaryBlocker.target === 'homing_xy' ||
      primaryBlocker.target === 'xy_origin' ||
      primaryBlocker.target === 'alarm' ||
      primaryBlocker.target === 'alerts' ||
      primaryBlocker.target === 'dust' ||
      primaryBlocker.target === 'load_file' ||
      primaryBlocker.target === 'recovery'
    ) {
      mock.revealTarget(primaryBlocker.target);
    } else if (hasGuideVisible) {
      panelPrefs.guideExpanded = true;
    } else {
      showLocalList = true;
    }
  }

  function onViewOtherBlockers() {
    if (hasGuideVisible) {
      panelPrefs.guideExpanded = !panelPrefs.guideExpanded;
    } else {
      showLocalList = !showLocalList;
    }
  }
</script>

<div class="cluster">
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
    use:tip={primaryBlocker ? primaryBlocker.fullExplanation : t('safety.startTip')}
    onclick={onStart}
  >
    <Play size={16} />
    {startLabel}
  </button>

  {#if mock.situation !== 'running' && primaryBlocker}
    <div class="blocker-strip" class:alarm={primaryBlocker.priority === 'alarm'}>
      <button
        type="button"
        class="primary-reminder"
        onclick={onPrimaryReminderClick}
        use:tip={primaryBlocker.fullExplanation}
      >
        {#if primaryBlocker.priority === 'alarm'}
          <ShieldAlert size={13} />
        {:else}
          <AlertTriangle size={13} />
        {/if}
        <span>{primaryBlocker.shortLabel}</span>
      </button>

      {#if otherCount > 0}
        <button
          type="button"
          class="others-link"
          aria-expanded={hasGuideVisible ? panelPrefs.guideExpanded : showLocalList}
          onclick={onViewOtherBlockers}
        >
          <span>{otherBlockersLabel}</span>
          {#if hasGuideVisible ? panelPrefs.guideExpanded : showLocalList}
            <ChevronUp size={12} />
          {:else}
            <ChevronDown size={12} />
          {/if}
        </button>
      {/if}
    </div>

    {#if !hasGuideVisible && showLocalList && otherCount > 0}
      <ul class="local-blockers">
        {#each blockers as issue (issue.id)}
          <li>
            <button type="button" class="lb-row" onclick={() => mock.navigateToBlocker(issue)}>
              <span class="lb-title">{issue.shortLabel}</span>
              <span class="lb-act">{issue.actionLabel}</span>
            </button>
          </li>
        {/each}
      </ul>
    {/if}
  {:else}
    <p class="note">{t('safety.estopNote')}</p>
  {/if}
</div>

<style>
  .cluster {
    display: grid;
    gap: var(--s2);
  }

  .stops {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: var(--s2);
  }

  .note {
    margin: 0;
    font-size: var(--fs-xs);
    color: var(--text-muted);
    line-height: 1.35;
  }

  .blocker-strip {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
    flex-wrap: wrap;
    font-size: var(--fs-xs);
  }

  .primary-reminder {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 2px 6px;
    border-radius: var(--radius);
    border: 1px solid var(--warning-border);
    background: var(--warning-tint);
    color: var(--warning);
    font-size: var(--fs-xs);
    font-weight: 600;
    cursor: pointer;
  }

  .blocker-strip.alarm .primary-reminder {
    border-color: var(--danger-border);
    background: var(--danger-tint);
    color: var(--danger-text);
  }

  .primary-reminder:hover {
    filter: brightness(1.08);
  }

  .others-link {
    display: inline-flex;
    align-items: center;
    gap: 3px;
    padding: 2px 4px;
    border: 0;
    border-radius: var(--radius);
    background: none;
    color: var(--accent-text);
    font-size: var(--fs-xs);
    font-weight: 600;
    cursor: pointer;
  }

  .others-link:hover {
    background: var(--bg-hover);
    text-decoration: underline;
  }

  .local-blockers {
    list-style: none;
    margin: 0;
    padding: 4px;
    border-radius: var(--radius);
    border: 1px solid var(--border);
    background: var(--bg-panel);
    display: grid;
    gap: 3px;
  }

  .lb-row {
    width: 100%;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
    padding: 4px 6px;
    border: 0;
    border-radius: var(--radius);
    background: none;
    color: var(--text-primary);
    font-size: var(--fs-xs);
    text-align: left;
    cursor: pointer;
  }

  .lb-row:hover {
    background: var(--bg-hover);
  }

  .lb-title {
    font-weight: 500;
  }

  .lb-act {
    color: var(--accent-text);
    font-weight: 600;
    white-space: nowrap;
  }
</style>
