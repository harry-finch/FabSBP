<script lang="ts">
  // Pavé de déplacements manuels (Jog) avec axes explicites (+X/-X, +Y/-Y,
  // +Z haut / -Z bas), sélecteur de pas + mode Continu (maintien homme-mort)
  // et arrêt immédiat au relâchement ou perte de focus fenêtre.
  import { onDestroy } from 'svelte';
  import { ArrowDown, ArrowLeft, ArrowRight, ArrowUp, KeyboardOff } from '@lucide/svelte';
  import { mock } from '../lib/mockMachine.svelte';
  import { t } from '../lib/i18n.svelte';
  import { tip } from '../lib/tip';

  const steps = [0.5, 1, 10, 50];
  const disabled = $derived(mock.situation === 'running' || mock.situation === 'alarm');

  function selectStep(s: number) {
    mock.stopContinuousJog();
    mock.jogContinuous = false;
    mock.jogStepMm = s;
  }

  function selectContinuous() {
    mock.stopContinuousJog();
    mock.jogContinuous = true;
  }

  function onPadDown(axis: 'x' | 'y' | 'z', dir: 1 | -1, e: PointerEvent) {
    if (disabled || !mock.jogContinuous || e.button !== 0) return;
    (e.currentTarget as HTMLElement).setPointerCapture?.(e.pointerId);
    mock.startContinuousJog(axis, dir);
  }

  function onPadUp() {
    if (mock.jogContinuous) {
      mock.stopContinuousJog();
    }
  }

  function onPadClick(axis: 'x' | 'y' | 'z', dir: 1 | -1) {
    if (disabled || mock.jogContinuous) return;
    mock.nudge(axis, dir);
  }

  onDestroy(() => {
    mock.stopContinuousJog();
  });
</script>

<div class="jog" use:tip={t('panels.jogTip')}>
  <div class="step-row">
    <span class="slbl">{t('panels.jogStep')}</span>
    <div class="steps" role="radiogroup" aria-label={t('panels.jogStep')}>
      {#each steps as s (s)}
        <button
          type="button"
          role="radio"
          aria-checked={!mock.jogContinuous && mock.jogStepMm === s}
          class:on={!mock.jogContinuous && mock.jogStepMm === s}
          onclick={() => selectStep(s)}
        >
          {s}
        </button>
      {/each}
      <button
        type="button"
        role="radio"
        aria-checked={mock.jogContinuous}
        class:on={mock.jogContinuous}
        onclick={selectContinuous}
      >
        Continu
      </button>
    </div>
  </div>

  <div class="pads">
    <div class="xy-pad">
      <span></span>
      <button
        class="btn pad"
        class:holding={mock.jogActiveAxis === '+Y'}
        type="button"
        {disabled}
        onclick={() => onPadClick('y', 1)}
        onpointerdown={(e) => onPadDown('y', 1, e)}
        onpointerup={onPadUp}
        onpointercancel={onPadUp}
        onpointerleave={onPadUp}
        aria-label="+Y"
      >
        <ArrowUp size={13} />+Y
      </button>
      <span></span>

      <button
        class="btn pad"
        class:holding={mock.jogActiveAxis === '-X'}
        type="button"
        {disabled}
        onclick={() => onPadClick('x', -1)}
        onpointerdown={(e) => onPadDown('x', -1, e)}
        onpointerup={onPadUp}
        onpointercancel={onPadUp}
        onpointerleave={onPadUp}
        aria-label="-X"
      >
        <ArrowLeft size={13} />-X
      </button>
      <span class="center">XY</span>
      <button
        class="btn pad"
        class:holding={mock.jogActiveAxis === '+X'}
        type="button"
        {disabled}
        onclick={() => onPadClick('x', 1)}
        onpointerdown={(e) => onPadDown('x', 1, e)}
        onpointerup={onPadUp}
        onpointercancel={onPadUp}
        onpointerleave={onPadUp}
        aria-label="+X"
      >
        +X<ArrowRight size={13} />
      </button>

      <span></span>
      <button
        class="btn pad"
        class:holding={mock.jogActiveAxis === '-Y'}
        type="button"
        {disabled}
        onclick={() => onPadClick('y', -1)}
        onpointerdown={(e) => onPadDown('y', -1, e)}
        onpointerup={onPadUp}
        onpointercancel={onPadUp}
        onpointerleave={onPadUp}
        aria-label="-Y"
      >
        <ArrowDown size={13} />-Y
      </button>
      <span></span>
    </div>

    <div class="z-pad">
      <button
        class="btn pad"
        class:holding={mock.jogActiveAxis === '+Z'}
        type="button"
        {disabled}
        onclick={() => onPadClick('z', 1)}
        onpointerdown={(e) => onPadDown('z', 1, e)}
        onpointerup={onPadUp}
        onpointercancel={onPadUp}
        onpointerleave={onPadUp}
        aria-label="+Z"
      >
        <ArrowUp size={13} />+Z
      </button>
      <span class="center">Z</span>
      <button
        class="btn pad"
        class:holding={mock.jogActiveAxis === '-Z'}
        type="button"
        {disabled}
        onclick={() => onPadClick('z', -1)}
        onpointerdown={(e) => onPadDown('z', -1, e)}
        onpointerup={onPadUp}
        onpointercancel={onPadUp}
        onpointerleave={onPadUp}
        aria-label="-Z"
      >
        <ArrowDown size={13} />-Z
      </button>
    </div>
  </div>

  <div class="kbd-state">
    <KeyboardOff size={12} />
    <span>
      {#if mock.jogContinuous}
        Maintenir un bouton pour déplacer en continu — arrêt au relâchement.
      {:else}
        {t('panels.jogArmed')} (pas en mm)
      {/if}
    </span>
  </div>
</div>

<style>
  .jog {
    display: grid;
    gap: var(--s2);
  }

  .step-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--s2);
  }

  .slbl {
    font-size: var(--fs-sm);
    color: var(--text-secondary);
  }

  .steps {
    display: flex;
    gap: 2px;
    padding: 2px;
    background: var(--segment-track);
    border: 1px solid var(--border);
    border-radius: var(--radius);
  }

  .steps button {
    border: 0;
    background: none;
    color: var(--text-muted);
    font-size: var(--fs-xs);
    padding: 2px 6px;
    border-radius: 3px;
  }

  .steps button.on {
    background: var(--bg-elevated);
    color: var(--text-primary);
    box-shadow: inset 0 0 0 1px var(--border);
  }

  .pads {
    display: grid;
    grid-template-columns: 1fr auto;
    gap: var(--s3);
    align-items: center;
  }

  .xy-pad {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 4px;
  }

  .z-pad {
    display: grid;
    gap: 4px;
    min-width: 66px;
  }

  .btn.pad {
    height: 32px;
    padding: 0 6px;
    font-size: var(--fs-xs);
    gap: 3px;
    touch-action: none;
  }

  .btn.pad.holding {
    background: var(--accent);
    border-color: var(--accent);
    color: #fff;
  }

  .center {
    display: grid;
    place-items: center;
    font-size: var(--fs-xs);
    font-weight: 700;
    color: var(--text-muted);
    height: 32px;
  }

  .kbd-state {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: var(--fs-xs);
    color: var(--text-muted);
  }
</style>
