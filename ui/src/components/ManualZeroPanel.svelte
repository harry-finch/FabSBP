<script lang="ts">
  // Définition manuelle séparée de X0, Y0 et Z0, référencement XY (IN2/IN3),
  // palpage Z (platine 3,2 mm) et choix explicite de la surface de référence Z
  // (Dessus du brut vs Plateau / martyr) avec alerte de discordance immédiate.
  import { AlertTriangle, BookOpen, CheckCircle2, Crosshair, Home, Target, Wrench } from '@lucide/svelte';
  import { mock, type ZSurface } from '../lib/mockMachine.svelte';
  import { t } from '../lib/i18n.svelte';
  import { tip } from '../lib/tip';
  import type { DiagramKind } from './TechnicalDiagram.svelte';

  let { onOpenDiagram }: { onOpenDiagram: (kind: DiagramKind) => void } = $props();

  const disabled = $derived(mock.situation === 'running');
  const motorizedBlocked = $derived(disabled || mock.liveMode);
</script>

<div class="zero-panel">
  <!-- 1. Référencement machine XY (fins de course IN2 / IN3 uniquement) -->
  <div class="row-head">
    <span class="sublabel">{t('zero.homeTitle')}</span>
    <button class="link-btn" type="button" onclick={() => onOpenDiagram('axes')}>
      <BookOpen size={11} />{t('zero.diagramBtn')}
    </button>
  </div>
  <button
    class="btn"
    type="button"
    disabled={motorizedBlocked}
    onclick={() => mock.homeXY()}
    use:tip={mock.liveMode ? 'Référencement XY motorisé réservé au jalon M12.2 (utilisez les zéros manuels en M12.1).' : t('trust.xyHomeTip')}
  >
    <Home size={13} />{t('panels.btnHomeXY')}{mock.liveMode ? ' (M12.2)' : ''}
  </button>

  <!-- 2. Définition manuelle séparée X0 / Y0 -->
  <div class="row-head">
    <span class="sublabel">{t('zero.xyTitle')}</span>
    <button class="link-btn" type="button" onclick={() => onOpenDiagram('xy_origin')}>
      <BookOpen size={11} />{t('zero.diagramBtn')}
    </button>
  </div>
  <div class="xy-btns">
    <button class="btn" type="button" {disabled} onclick={() => mock.setManualZero('x')} use:tip={t('zero.x0Tip')}>
      <Crosshair size={13} />{t('zero.setX0')}
    </button>
    <button class="btn" type="button" {disabled} onclick={() => mock.setManualZero('y')} use:tip={t('zero.y0Tip')}>
      <Crosshair size={13} />{t('zero.setY0')}
    </button>
  </div>

  <!-- 3. Référence Z0 : choix explicite Dessus du brut vs Plateau / martyr -->
  <div class="row-head">
    <span class="sublabel">{t('zero.zTitle')}</span>
    <button class="link-btn" type="button" onclick={() => onOpenDiagram('z_reference')}>
      <BookOpen size={11} />{t('zero.diagramBtn')}
    </button>
  </div>

  <div class="surface-pick" role="radiogroup" aria-label={t('zero.surfaceLabel')}>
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

  {#if mock.loadedJob}
    <div class="z-check" class:mismatch={mock.zSurfaceMismatch}>
      {#if mock.zSurfaceMismatch}
        <AlertTriangle size={12} />
        <span>
          {t('zero.mismatchText', {
            file: mock.loadedJob.name,
            expected:
              mock.loadedJob.declaredZSurface === 'spoilboard'
                ? t('zero.surfaceSpoilboard')
                : t('zero.surfaceStock'),
          })}
        </span>
      {:else}
        <CheckCircle2 size={12} />
        <span>{t('zero.matchText', { file: mock.loadedJob.name })}</span>
      {/if}
    </div>
  {/if}

  <div class="xy-btns">
    <button class="btn" type="button" {disabled} onclick={() => mock.setManualZero('z')} use:tip={t('zero.z0ManualTip')}>
      <Crosshair size={13} />{t('zero.setZ0Manual')}
    </button>
    <button
      class="btn"
      type="button"
      disabled={motorizedBlocked}
      onclick={() => mock.probeZPlate()}
      use:tip={mock.liveMode ? 'Palpage Z motorisé sur platine IN1 réservé au jalon M12.2.' : t('zero.z0ProbeTip')}
    >
      <Target size={13} />{t('zero.probeZ')}{mock.liveMode ? ' (M12.2)' : ''}
    </button>
  </div>

  <button
    class="btn"
    type="button"
    {disabled}
    onclick={() => void mock.goToToolChangePosition()}
    use:tip={t('zero.toolChangeTip')}
  >
    <Wrench size={13} />{t('zero.toolChangeBtn')}
  </button>

  <button class="link-btn left-align" type="button" onclick={() => onOpenDiagram('z_plate')}>
    <BookOpen size={11} />{t('zero.plateDiagramBtn')}
  </button>
</div>

<style>
  .zero-panel {
    display: grid;
    gap: 6px;
  }

  .row-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-top: 4px;
  }

  .row-head:first-child {
    margin-top: 0;
  }

  .sublabel {
    font-size: var(--fs-xs);
    font-weight: 600;
    color: var(--text-section);
    text-transform: uppercase;
    letter-spacing: 0.04em;
  }

  .link-btn {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    border: 0;
    background: none;
    padding: 1px 4px;
    border-radius: var(--radius);
    color: var(--accent-text);
    font-size: var(--fs-xs);
  }

  .link-btn:hover {
    background: var(--bg-hover);
  }

  .link-btn.left-align {
    justify-self: start;
  }

  .xy-btns {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 6px;
  }

  .surface-pick {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 2px;
    padding: 2px;
    background: var(--segment-track);
    border: 1px solid var(--border);
    border-radius: var(--radius);
  }

  .surface-pick button {
    border: 0;
    border-radius: 3px;
    background: none;
    color: var(--text-muted);
    font-size: var(--fs-xs);
    font-weight: 500;
    padding: 4px 6px;
  }

  .surface-pick button.on {
    background: var(--bg-elevated);
    color: var(--text-primary);
    box-shadow: inset 0 0 0 1px var(--border-strong);
  }

  .z-check {
    display: flex;
    align-items: flex-start;
    gap: 6px;
    padding: 5px 7px;
    border-radius: var(--radius);
    background: var(--success-tint);
    border: 1px solid var(--success-border);
    color: var(--success);
    font-size: var(--fs-xs);
    line-height: 1.3;
  }

  .z-check.mismatch {
    background: var(--danger-tint);
    border-color: var(--danger-border);
    color: var(--danger-text);
  }
</style>
