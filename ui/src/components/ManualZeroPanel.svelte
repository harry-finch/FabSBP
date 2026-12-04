<script lang="ts">
  // Panneau compact des origines : référencement XY (IN2/IN3), pose séparée X0/Y0,
  // choix de surface Z0 (Dessus du brut vs Plateau / martyr), Z0 manuel / Palper Z
  // et position changement d'outil. L'état détaillé des capteurs est en mode Expert (panneau droit).
  import { AlertTriangle, BookOpen, Crosshair, Home, Target, Wrench } from '@lucide/svelte';
  import { mock, type ZSurface } from '../lib/mockMachine.svelte';
  import { panelPrefs } from '../lib/panelPrefs.svelte';
  import { t } from '../lib/i18n.svelte';
  import { tip } from '../lib/tip';
  import type { DiagramKind } from './TechnicalDiagram.svelte';

  let { onOpenDiagram }: { onOpenDiagram: (kind: DiagramKind) => void } = $props();

  let homeEl = $state<HTMLElement | null>(null);
  let xyEl = $state<HTMLElement | null>(null);
  let zEl = $state<HTMLElement | null>(null);

  const disabled = $derived(mock.situation === 'running' || mock.liveMoving);
  const homeDisabled = $derived(
    disabled || (mock.liveMode && (mock.in2XProx || mock.in3YProx || mock.in4Stop)),
  );
  const probeZDisabled = $derived(
    disabled || (mock.liveMode && (!mock.in1ZPlateHigh || mock.in4Stop)),
  );

  $effect(() => {
    void panelPrefs.highlightNonce;
    const target = panelPrefs.highlightTarget;
    const el =
      target === 'homing_xy'
        ? homeEl
        : target === 'xy_origin'
          ? xyEl
          : target === 'z_reference'
            ? zEl
            : null;
    if (el) {
      el.scrollIntoView({ behavior: 'smooth', block: 'nearest' });
    }
  });
</script>

<div class="zero-panel">
  {#if mock.liveMode}
    {#if mock.liveActiveOperation}
      <div class="op-banner">{mock.liveActiveOperation}</div>
    {/if}

    {#if mock.liveLastError}
      <div class="op-err" role="alert">{mock.liveLastError}</div>
    {/if}

    {#if mock.livePlateReminder}
      <div class="plate-warn" role="status">
        <AlertTriangle size={13} />
        <span>
          Palpage Z validé
          {#if mock.liveZProbeRepeatabilityMm !== null}
            (±{mock.liveZProbeRepeatabilityMm.toFixed(2)} mm)
          {/if}
          — <strong>retirez la platine Z !</strong>
        </span>
      </div>
    {/if}
  {/if}

  <!-- 1. Référencement machine XY + Origines manuelles X0 / Y0 -->
  <div class="focus-group" class:highlighted={panelPrefs.highlightTarget === 'homing_xy'} bind:this={homeEl}>
    <button
      class="btn full"
      type="button"
      disabled={homeDisabled}
      onclick={() => mock.homeXY()}
      use:tip={mock.liveMode && (mock.in2XProx || mock.in3YProx)
        ? 'Capteur IN2 ou IN3 déjà actif : dégagez l’axe avant de lancer le référencement XY.'
        : t('trust.xyHomeTip')}
    >
      <Home size={13} />{t('panels.btnHomeXY')}
    </button>
  </div>

  <div class="focus-group xy-btns" class:highlighted={panelPrefs.highlightTarget === 'xy_origin'} bind:this={xyEl}>
    <button class="btn" type="button" {disabled} onclick={() => mock.setManualZero('x')} use:tip={t('zero.x0Tip')}>
      <Crosshair size={13} />{t('zero.setX0')}
    </button>
    <button class="btn" type="button" {disabled} onclick={() => mock.setManualZero('y')} use:tip={t('zero.y0Tip')}>
      <Crosshair size={13} />{t('zero.setY0')}
    </button>
  </div>

  <!-- 2. Référence Z0 : choix surface Brut / Plateau + Z0 manuel / Palper Z -->
  <div
    class="focus-group z-group"
    class:highlighted={panelPrefs.highlightTarget === 'z_reference'}
    class:z-warn={mock.zSurfaceMismatch || !mock.zRefTrusted}
    bind:this={zEl}
  >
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

    <div class="xy-btns">
      <button class="btn" type="button" {disabled} onclick={() => mock.setManualZero('z')} use:tip={t('zero.z0ManualTip')}>
        <Crosshair size={13} />{t('zero.setZ0Manual')}
      </button>
      <button
        class="btn"
        type="button"
        disabled={probeZDisabled}
        onclick={() => mock.probeZPlate()}
        use:tip={mock.liveMode && !mock.in1ZPlateHigh
          ? 'Platine Z (IN1) déjà en contact : vérifiez la platine et la pince crocodile avant de palper.'
          : t('zero.z0ProbeTip')}
      >
        <Target size={13} />{t('zero.probeZ')}
      </button>
    </div>
  </div>

  <div class="foot-row">
    <button
      class="btn grow"
      type="button"
      {disabled}
      onclick={() => void mock.goToToolChangePosition()}
      use:tip={t('zero.toolChangeTip')}
    >
      <Wrench size={13} />{t('zero.toolChangeBtn')}
    </button>
    <button
      class="btn quiet icon"
      type="button"
      onclick={() => onOpenDiagram('z_reference')}
      use:tip={'Voir les schémas d’axes, origines et platine Z'}
      aria-label={t('zero.diagramBtn')}
    >
      <BookOpen size={13} />
    </button>
  </div>
</div>

<style>
  .zero-panel {
    display: grid;
    gap: 6px;
  }

  .focus-group {
    border-radius: var(--radius);
    transition: box-shadow 180ms ease, background 180ms ease;
  }

  .focus-group.highlighted {
    box-shadow: 0 0 0 2px var(--accent);
    background: var(--accent-tint);
    padding: 4px;
    margin: -4px;
  }

  .z-group {
    display: grid;
    gap: 6px;
  }

  .z-group.z-warn .surface-pick {
    border-color: var(--warning-border);
  }

  .full {
    width: 100%;
  }

  .xy-btns {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 6px;
  }

  .foot-row {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .grow {
    flex: 1;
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

  .op-banner {
    padding: 5px 7px;
    border-radius: var(--radius);
    background: var(--accent-tint, rgba(56, 189, 248, 0.12));
    border: 1px solid var(--accent);
    color: var(--text-primary);
    font-size: var(--fs-xs);
    font-weight: 600;
  }

  .op-err {
    padding: 5px 7px;
    border-radius: var(--radius);
    background: var(--danger-tint);
    border: 1px solid var(--danger-border);
    color: var(--danger-text);
    font-size: var(--fs-xs);
  }

  .plate-warn {
    display: flex;
    align-items: flex-start;
    gap: 6px;
    padding: 6px 8px;
    border-radius: var(--radius);
    background: var(--warning-tint);
    border: 1px solid var(--warning-border);
    color: var(--warning);
    font-size: var(--fs-xs);
    line-height: 1.35;
  }
</style>
