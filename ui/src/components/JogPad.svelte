<script lang="ts">
  // Pavé de déplacements manuels (Jog) avec axes explicites (+X/-X, +Y/-Y,
  // +Z haut / -Z bas), sélecteur de pas et indicateur de sécurité clavier.
  import { ArrowDown, ArrowLeft, ArrowRight, ArrowUp, KeyboardOff } from '@lucide/svelte';
  import { mock } from '../lib/mockMachine.svelte';
  import { t } from '../lib/i18n.svelte';
  import { tip } from '../lib/tip';

  const steps = [0.5, 1, 10, 50];
  const disabled = $derived(mock.situation === 'running' || mock.situation === 'alarm');
</script>

<div class="jog" use:tip={t('panels.jogTip')}>
  <div class="step-row">
    <span class="slbl">{t('panels.jogStep')}</span>
    <div class="steps" role="radiogroup" aria-label={t('panels.jogStep')}>
      {#each steps as s (s)}
        <button
          type="button"
          role="radio"
          aria-checked={mock.jogStepMm === s}
          class:on={mock.jogStepMm === s}
          onclick={() => (mock.jogStepMm = s)}
        >
          {s} mm
        </button>
      {/each}
    </div>
  </div>

  <div class="pads">
    <div class="xy-pad">
      <span></span>
      <button class="btn pad" type="button" {disabled} onclick={() => mock.nudge('y', 1)} aria-label="+Y">
        <ArrowUp size={13} />+Y
      </button>
      <span></span>

      <button class="btn pad" type="button" {disabled} onclick={() => mock.nudge('x', -1)} aria-label="-X">
        <ArrowLeft size={13} />-X
      </button>
      <span class="center">XY</span>
      <button class="btn pad" type="button" {disabled} onclick={() => mock.nudge('x', 1)} aria-label="+X">
        +X<ArrowRight size={13} />
      </button>

      <span></span>
      <button class="btn pad" type="button" {disabled} onclick={() => mock.nudge('y', -1)} aria-label="-Y">
        <ArrowDown size={13} />-Y
      </button>
      <span></span>
    </div>

    <div class="z-pad">
      <button class="btn pad" type="button" {disabled} onclick={() => mock.nudge('z', 1)} aria-label="+Z">
        <ArrowUp size={13} />+Z
      </button>
      <span class="center">Z</span>
      <button class="btn pad" type="button" {disabled} onclick={() => mock.nudge('z', -1)} aria-label="-Z">
        <ArrowDown size={13} />-Z
      </button>
    </div>
  </div>

  <div class="kbd-state">
    <KeyboardOff size={12} />
    <span>{t('panels.jogArmed')}</span>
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
