<script lang="ts">
  // Bandeau compact de préparation guidée (`M9A` / `R-038` / `R-039`) affiché en mode « Guidé »
  // au-dessus de la prévisualisation 2D/3D pendant la préparation.
  // - Affiche l'explication complète du blocage prioritaire une seule fois (attendu + constaté + lien d'action).
  // - Si Z0 manque ou est discordant, propose le choix de surface (Brut vs Martyr) sans déclencher le palpage.
  // - Résume sur une ligne les étapes déjà acquises en distinguant Réf. machine XY, X0 et Y0.
  import {
    AlertTriangle,
    ArrowRight,
    BookOpen,
    CheckCircle2,
    ChevronDown,
    ChevronUp,
    ShieldAlert,
  } from '@lucide/svelte';
  import { mock, type BlockingIssue, type ZSurface } from '../lib/mockMachine.svelte';
  import { panelPrefs } from '../lib/panelPrefs.svelte';
  import { t } from '../lib/i18n.svelte';
  import type { DiagramKind } from './TechnicalDiagram.svelte';

  let { onOpenDiagram }: { onOpenDiagram: (kind: DiagramKind) => void } = $props();

  const issues = $derived(mock.blockingIssues);
  const headline = $derived<BlockingIssue | null>(issues.length > 0 ? issues[0] : null);
  const zNeedsAttention = $derived(!mock.zRefTrusted || mock.zSurfaceMismatch);
  const zSurfaceShort = $derived(
    mock.establishedZSurface === 'spoilboard' ? t('trust.zSurfaceSpoilboard') : t('trust.zSurfaceStock'),
  );

  // Résumé des étapes acquises sur une ligne en distinguant Réf. machine XY, X0, Y0 et Z0 (`R-038`).
  const acquiredItems = $derived.by(() => {
    const items: { id: string; label: string }[] = [];
    if (mock.xyHomed) {
      items.push({ id: 'xy_home', label: t('guide.acquiredXyHome') });
    }
    if (mock.xOriginTrusted) {
      items.push({ id: 'x0', label: t('guide.acquiredX0') });
    }
    if (mock.yOriginTrusted) {
      items.push({ id: 'y0', label: t('guide.acquiredY0') });
    }
    if (mock.zRefTrusted && !mock.zSurfaceMismatch) {
      items.push({ id: 'z0', label: t('guide.acquiredZ0', { surface: zSurfaceShort }) });
    }
    return items;
  });

  function diagramForIssue(issue: BlockingIssue): DiagramKind | null {
    switch (issue.id) {
      case 'z_surface_mismatch':
        return 'z_reference';
      case 'z_ref_missing':
        return 'z_plate';
      case 'xy_not_homed':
        return 'axes';
      case 'xy_origin_unconfirmed':
      case 'envelope_oob':
        return 'xy_origin';
      case 'tool_fixture_unconfirmed':
        return 'z_reference';
      default:
        return null;
    }
  }

  $effect(() => {
    if (issues.length === 0 && panelPrefs.guideExpanded) {
      panelPrefs.guideExpanded = false;
    }
  });
</script>

{#if !mock.expertMode && mock.loadedJob !== null && mock.situation !== 'running' && mock.situation !== 'paused'}
  {#if headline}
    {@const hDiagram = diagramForIssue(headline)}
    <div
      class="guide-wrap"
      class:bad={headline.priority === 'alarm' || headline.id === 'z_surface_mismatch' || headline.id === 'envelope_oob'}
      class:inv={headline.priority !== 'alarm' && headline.id !== 'z_surface_mismatch' && headline.id !== 'envelope_oob'}
    >
      <div
        class="guide-bar"
        role="button"
        tabindex="0"
        aria-expanded={panelPrefs.guideExpanded}
        onclick={() => (panelPrefs.guideExpanded = !panelPrefs.guideExpanded)}
        onkeydown={(e) => {
          if (e.key === 'Enter' || e.key === ' ') {
            e.preventDefault();
            panelPrefs.guideExpanded = !panelPrefs.guideExpanded;
          }
        }}
      >
        <div class="g-icon">
          {#if headline.priority === 'alarm' || headline.id === 'z_surface_mismatch'}
            <ShieldAlert size={15} />
          {:else}
            <AlertTriangle size={15} />
          {/if}
        </div>

        <span class="g-count tabular">
          {issues.length === 1
            ? t('guide.remainingOne')
            : t('guide.remainingMany', { n: issues.length })}
        </span>

        <div class="g-copy">
          <strong>{headline.title}</strong>
          <span class="g-sub">{headline.fullExplanation}</span>
        </div>

        <div class="g-actions">
          {#if hDiagram}
            <button
              type="button"
              class="btn sm quiet"
              onclick={(e) => {
                e.stopPropagation();
                onOpenDiagram(hDiagram);
              }}
            >
              <BookOpen size={12} />{t('zero.diagramBtn')}
            </button>
          {/if}
          {#if headline.secondaryActionLabel && headline.secondaryTarget}
            {@const secTarget = headline.secondaryTarget}
            <button
              type="button"
              class="btn sm quiet"
              onclick={(e) => {
                e.stopPropagation();
                mock.revealTarget(secTarget);
              }}
            >
              {headline.secondaryActionLabel}
            </button>
          {/if}
          <button
            type="button"
            class="btn sm primary"
            onclick={(e) => {
              e.stopPropagation();
              mock.navigateToBlocker(headline);
            }}
          >
            {headline.actionLabel}
            {#if headline.target === 'z_reference' || headline.target === 'xy_origin' || headline.target === 'homing_xy' || headline.target === 'alerts' || headline.target === 'alarm'}
              <ArrowRight size={12} />
            {/if}
          </button>
          {#if issues.length > 1}
            <span class="chev" aria-hidden="true">
              {#if panelPrefs.guideExpanded}<ChevronUp size={14} />{:else}<ChevronDown size={14} />{/if}
            </span>
          {/if}
        </div>
      </div>

      <!-- Si Z0 manque ou est discordant, montrer le choix Brut vs Martyr sans déclencher le palpage (`R-038`, `R-039`) -->
      {#if zNeedsAttention}
        <div class="z-inline">
          <span class="z-lbl">{t('guide.zSurfacePrompt')}</span>
          <div class="z-seg" role="radiogroup" aria-label={t('zero.surfaceLabel')}>
            {#each [['stock_top', t('zero.surfaceStock')], ['spoilboard', t('zero.surfaceSpoilboard')]] as [val, lbl] (val)}
              <button
                type="button"
                role="radio"
                aria-checked={mock.establishedZSurface === val}
                class:on={mock.establishedZSurface === val}
                onclick={() => mock.setZSurface(val as ZSurface)}
              >
                {lbl}
              </button>
            {/each}
          </div>
        </div>
      {/if}

      <!-- Résumé des étapes déjà acquises sur une ligne (`R-038`) -->
      {#if acquiredItems.length > 0}
        <div class="acquired-line">
          <span class="acq-kicker">{t('guide.acquiredLabel')} :</span>
          {#each acquiredItems as item (item.id)}
            <span class="acq-chip">
              <CheckCircle2 size={11} />
              {item.label}
            </span>
          {/each}
        </div>
      {/if}

      {#if panelPrefs.guideExpanded && issues.length > 1}
        <div class="guide-drawer">
          <div class="drawer-hint">{t('guide.allBlockersHint')}</div>
          <ul class="rem-list">
            {#each issues as issue (issue.id)}
              {@const d = diagramForIssue(issue)}
              <li
                class="rem-item"
                class:bad={issue.priority === 'alarm' || issue.id === 'z_surface_mismatch' || issue.id === 'envelope_oob'}
                class:inv={issue.priority !== 'alarm' && issue.id !== 'z_surface_mismatch' && issue.id !== 'envelope_oob'}
              >
                <div class="rem-copy">
                  <strong>{issue.title}</strong>
                  <span>{issue.fullExplanation}</span>
                </div>
                <div class="rem-btns">
                  {#if d}
                    <button
                      type="button"
                      class="btn sm quiet"
                      onclick={(e) => {
                        e.stopPropagation();
                        onOpenDiagram(d);
                      }}
                    >
                      <BookOpen size={11} />{t('zero.diagramBtn')}
                    </button>
                  {/if}
                  {#if issue.secondaryActionLabel && issue.secondaryTarget}
                    {@const secTarget = issue.secondaryTarget}
                    <button
                      type="button"
                      class="btn sm quiet"
                      onclick={(e) => {
                        e.stopPropagation();
                        mock.revealTarget(secTarget);
                      }}
                    >
                      {issue.secondaryActionLabel}
                    </button>
                  {/if}
                  <button
                    type="button"
                    class="btn sm primary"
                    onclick={(e) => {
                      e.stopPropagation();
                      mock.navigateToBlocker(issue);
                    }}
                  >
                    {issue.actionLabel}
                  </button>
                </div>
              </li>
            {/each}
          </ul>
        </div>
      {/if}
    </div>
  {:else if mock.canStart && mock.situation === 'ready'}
    <div class="guide-ready">
      <CheckCircle2 size={14} />
      <span>{t('guide.readyBanner')}</span>
      {#if acquiredItems.length > 0}
        <span class="ready-acq">
          {#each acquiredItems as item (item.id)}
            <span class="acq-chip ok">{item.label}</span>
          {/each}
        </span>
      {/if}
    </div>
  {/if}
{/if}

<style>
  .guide-wrap {
    border-radius: var(--radius-lg);
    border: 1px solid var(--border-strong);
    background: var(--bg-panel);
    overflow: hidden;
  }

  .guide-wrap.inv {
    border-color: var(--warning-border);
    background: var(--warning-tint);
  }

  .guide-wrap.bad {
    border-color: var(--danger-border);
    background: var(--danger-tint);
  }

  .guide-bar {
    display: flex;
    align-items: center;
    gap: var(--s2);
    padding: 7px var(--s3);
    cursor: pointer;
    user-select: none;
  }

  .guide-bar:hover {
    background: var(--bg-hover);
  }

  .g-icon {
    display: grid;
    place-items: center;
    flex: none;
    color: var(--accent-text);
  }

  .guide-wrap.inv .g-icon {
    color: var(--warning);
  }

  .guide-wrap.bad .g-icon {
    color: var(--danger-text);
  }

  .g-count {
    padding: 2px 7px;
    border-radius: 999px;
    background: var(--accent-tint);
    color: var(--accent-text);
    font-size: var(--fs-xs);
    font-weight: 700;
    white-space: nowrap;
    flex: none;
  }

  .guide-wrap.inv .g-count {
    background: var(--bg-panel);
    color: var(--warning);
  }

  .guide-wrap.bad .g-count {
    background: var(--bg-panel);
    color: var(--danger-text);
  }

  .g-copy {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: baseline;
    gap: 8px;
    flex-wrap: wrap;
    font-size: var(--fs-sm);
  }

  .g-sub {
    font-size: var(--fs-xs);
    color: var(--text-secondary);
    line-height: 1.35;
  }

  .guide-wrap.bad .g-sub {
    color: var(--danger-text);
    font-weight: 500;
  }

  .g-actions {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    flex-shrink: 0;
  }

  .chev {
    display: grid;
    place-items: center;
    color: var(--text-muted);
  }

  .z-inline {
    display: flex;
    align-items: center;
    gap: var(--s2);
    padding: 5px var(--s3);
    border-top: 1px solid var(--border);
    background: var(--bg-panel);
    font-size: var(--fs-xs);
  }

  .z-lbl {
    color: var(--text-secondary);
    font-weight: 600;
    white-space: nowrap;
  }

  .z-seg {
    display: inline-flex;
    padding: 2px;
    gap: 2px;
    background: var(--segment-track);
    border: 1px solid var(--border);
    border-radius: var(--radius);
  }

  .z-seg button {
    border: 0;
    border-radius: 3px;
    background: none;
    color: var(--text-muted);
    font-size: var(--fs-xs);
    font-weight: 500;
    padding: 3px 8px;
  }

  .z-seg button.on {
    background: var(--bg-elevated);
    color: var(--text-primary);
    box-shadow: inset 0 0 0 1px var(--border-strong);
  }

  .acquired-line {
    display: flex;
    align-items: center;
    gap: 6px;
    flex-wrap: wrap;
    padding: 4px var(--s3);
    border-top: 1px solid var(--divider);
    background: var(--bg-panel);
    font-size: var(--fs-xs);
  }

  .acq-kicker {
    color: var(--text-muted);
    font-weight: 600;
  }

  .acq-chip {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 1px 6px;
    border-radius: var(--radius);
    background: var(--success-tint);
    border: 1px solid var(--success-border);
    color: var(--success);
    font-size: var(--fs-xs);
    font-weight: 500;
    white-space: nowrap;
  }

  .guide-drawer {
    display: grid;
    gap: 6px;
    padding: 8px var(--s3) 10px;
    border-top: 1px solid var(--border);
    background: var(--bg-workspace);
  }

  .drawer-hint {
    font-size: var(--fs-xs);
    color: var(--text-secondary);
  }

  .rem-list {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    gap: 5px;
  }

  .rem-item {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--s2);
    padding: 6px 8px;
    border-radius: var(--radius);
    border: 1px solid var(--border);
    background: var(--bg-panel);
  }

  .rem-item.inv {
    border-color: var(--warning-border);
  }

  .rem-item.bad {
    border-color: var(--danger-border);
  }

  .rem-copy {
    display: grid;
    gap: 2px;
    min-width: 0;
    font-size: var(--fs-xs);
  }

  .rem-copy span {
    color: var(--text-secondary);
    line-height: 1.35;
  }

  .rem-item.bad .rem-copy span {
    color: var(--danger-text);
  }

  .rem-btns {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    flex-shrink: 0;
  }

  .guide-ready {
    display: flex;
    align-items: center;
    gap: 7px;
    flex-wrap: wrap;
    padding: 5px var(--s3);
    border-radius: var(--radius-lg);
    border: 1px solid var(--success-border);
    background: var(--success-tint);
    color: var(--success);
    font-size: var(--fs-xs);
    font-weight: 600;
  }

  .ready-acq {
    margin-left: auto;
    display: inline-flex;
    align-items: center;
    gap: 4px;
    flex-wrap: wrap;
  }

  .acq-chip.ok {
    background: var(--bg-panel);
  }
</style>
