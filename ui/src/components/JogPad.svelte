<script lang="ts">
  // Pavé de déplacements manuels (Jog) avec axes explicites (+X/-X, +Y/-Y,
  // +Z haut / -Z bas), sélecteur de pas + mode Continu (maintien homme-mort)
  // et arrêt immédiat au relâchement ou perte de focus fenêtre.
  import { onDestroy } from 'svelte';
  import { ArrowDown, ArrowLeft, ArrowRight, ArrowUp, Keyboard, KeyboardOff } from '@lucide/svelte';
  import { mock } from '../lib/mockMachine.svelte';
  import { ui } from '../lib/ui.svelte';
  import { t } from '../lib/i18n.svelte';
  import { tip } from '../lib/tip';

  let { keyboardBlocked = false }: { keyboardBlocked?: boolean } = $props();

  const steps = [0.1, 1, 10, 50];
  const speeds = [10, 25, 50, 85];
  const disabled = $derived(
    mock.situation === 'running' || mock.situation === 'alarm' || mock.pauseStatus === 'requested',
  );
  const continuousBlocked = $derived(disabled || (mock.liveMode && mock.situation === 'paused'));
  let activeKeyCode = $state<string | null>(null);

  function selectStep(s: number) {
    activeKeyCode = null;
    mock.stopContinuousJog();
    mock.jogContinuous = false;
    mock.jogStepMm = s;
  }

  function selectContinuous() {
    if (continuousBlocked) return;
    activeKeyCode = null;
    mock.stopContinuousJog();
    mock.jogContinuous = true;
  }

  $effect(() => {
    if (mock.liveMode && mock.situation === 'paused' && mock.jogContinuous) {
      mock.stopContinuousJog();
      mock.jogContinuous = false;
    }
  });

  function blurActiveInput() {
    if (typeof document !== 'undefined' && document.activeElement instanceof HTMLInputElement) {
      document.activeElement.blur();
    }
  }

  function onPadDown(axis: 'x' | 'y' | 'z', dir: 1 | -1, e: PointerEvent) {
    if (disabled || !mock.jogContinuous || e.button !== 0) return;
    blurActiveInput();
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
    blurActiveInput();
    mock.nudge(axis, dir);
  }

  function resolveJogKey(e: KeyboardEvent): { axis: 'x' | 'y' | 'z'; dir: 1 | -1 } | null {
    if (e.code === 'ArrowLeft') return { axis: 'x', dir: -1 };
    if (e.code === 'ArrowRight') return { axis: 'x', dir: 1 };
    if (e.code === 'PageUp' || (e.shiftKey && e.code === 'ArrowUp')) return { axis: 'z', dir: 1 };
    if (e.code === 'PageDown' || (e.shiftKey && e.code === 'ArrowDown')) return { axis: 'z', dir: -1 };
    if (e.code === 'ArrowUp') return { axis: 'y', dir: 1 };
    if (e.code === 'ArrowDown') return { axis: 'y', dir: -1 };
    return null;
  }

  function onWindowKeydown(e: KeyboardEvent) {
    if (keyboardBlocked || !mock.jogContinuous || disabled || ui.help || mock.confirmation) return;
    const el = e.target as HTMLElement | null;
    if (
      el &&
      (el.tagName === 'INPUT' || el.tagName === 'TEXTAREA' || el.tagName === 'SELECT' || el.isContentEditable)
    ) {
      return;
    }
    if (document.querySelector('dialog[open]')) return;

    if (e.key === 'Escape' || e.code === 'Space') {
      if (activeKeyCode !== null) {
        activeKeyCode = null;
        mock.stopContinuousJog();
      }
      return;
    }

    const mapping = resolveJogKey(e);
    if (!mapping) return;
    e.preventDefault();
    if (e.repeat || activeKeyCode === e.code) return;
    activeKeyCode = e.code;
    mock.startContinuousJog(mapping.axis, mapping.dir);
  }

  function onWindowKeyup(e: KeyboardEvent) {
    if (activeKeyCode !== null && (e.code === activeKeyCode || e.key === 'Shift')) {
      activeKeyCode = null;
      mock.stopContinuousJog();
    }
  }

  onDestroy(() => {
    activeKeyCode = null;
    mock.stopContinuousJog();
  });
</script>

<svelte:window onkeydown={onWindowKeydown} onkeyup={onWindowKeyup} />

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
        disabled={continuousBlocked}
        onclick={selectContinuous}
        use:tip={mock.liveMode && mock.situation === 'paused'
          ? 'Pendant une pause LEVEL 6, utilisez uniquement le jog pas-à-pas borné.'
          : ''}
      >
        Continu
      </button>
    </div>
  </div>

  {#if mock.liveMode}
    <div class="step-row">
      <span class="slbl">Vitesse (mm/s)</span>
      <div class="steps" role="radiogroup" aria-label="Vitesse de jog (mm/s)">
        {#each speeds as spd (spd)}
          <button
            type="button"
            role="radio"
            aria-checked={mock.jogSpeedMmS === spd}
            class:on={mock.jogSpeedMmS === spd}
            onclick={() => (mock.jogSpeedMmS = spd)}
          >
            {spd}
          </button>
        {/each}
      </div>
    </div>
  {/if}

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

  <div class="kbd-state" class:armed={mock.jogContinuous && !disabled}>
    {#if mock.jogContinuous && !disabled}
      <Keyboard size={12} />
      <span>Clavier actif : ← → (X) · ↑ ↓ (Y) · PgUp/PgDn ou Maj+↑↓ (Z) — arrêt au relâchement.</span>
    {:else}
      <KeyboardOff size={12} />
      <span>{t('panels.jogArmed')} (pas en mm)</span>
    {/if}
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

  .kbd-state.armed {
    color: var(--accent-text);
    font-weight: 500;
  }
</style>
