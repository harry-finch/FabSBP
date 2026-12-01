<script lang="ts">
  // Envoi de la fraise à des coordonnées précises (X, Y, Z) dans le repère
  // Travail ou Machine. Respecte strictement la règle controller-ux-ui :
  // aucune frappe intermédiaire n'émet de mouvement ; validation explicite
  // (bouton ou Entrée), Échap annule, bornes contrôlées sur le plateau 600×1200.
  import { Navigation, ShieldCheck } from '@lucide/svelte';
  import { mock, TABLE_X_MM, TABLE_Y_MM, TABLE_Z_MM } from '../lib/mockMachine.svelte';
  import { t } from '../lib/i18n.svelte';
  import { tip } from '../lib/tip';

  let frame = $state<'work' | 'machine'>('work');
  let safeZFirst = $state(true);
  let draftX = $state('0.00');
  let draftY = $state('0.00');
  let draftZ = $state('25.00');

  const disabled = $derived(mock.situation === 'running' || mock.situation === 'alarm');

  function syncFromCurrent() {
    const x = frame === 'work' ? mock.workX : mock.machineX;
    const y = frame === 'work' ? mock.workY : mock.machineY;
    const z = frame === 'work' ? mock.workZ : mock.machineZ;
    draftX = x.toFixed(2);
    draftY = y.toFixed(2);
    draftZ = z.toFixed(2);
  }

  const parsedX = $derived(Number(draftX.replace(',', '.')));
  const parsedY = $derived(Number(draftY.replace(',', '.')));
  const parsedZ = $derived(Number(draftZ.replace(',', '.')));

  const targetMachineX = $derived(frame === 'work' ? parsedX + mock.originOffsetX : parsedX);
  const targetMachineY = $derived(frame === 'work' ? parsedY + mock.originOffsetY : parsedY);
  const targetMachineZ = $derived(frame === 'work' ? parsedZ + mock.originOffsetZ : parsedZ);

  const boundsError = $derived.by(() => {
    if (!Number.isFinite(parsedX) || !Number.isFinite(parsedY) || !Number.isFinite(parsedZ)) {
      return t('goto.errInvalid');
    }
    if (targetMachineX < 0 || targetMachineX > TABLE_X_MM) {
      return t('goto.errX', { max: String(TABLE_X_MM) });
    }
    if (targetMachineY < 0 || targetMachineY > TABLE_Y_MM) {
      return t('goto.errY', { max: String(TABLE_Y_MM) });
    }
    if (targetMachineZ < 0 || targetMachineZ > TABLE_Z_MM) {
      return t('goto.errZ', { max: String(TABLE_Z_MM) });
    }
    return null;
  });

  function commitMove(e: SubmitEvent) {
    e.preventDefault();
    if (disabled || boundsError) return;
    mock.goToCoordinates(frame, parsedX, parsedY, parsedZ, safeZFirst);
  }

  function onKeydown(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      e.stopPropagation();
      syncFromCurrent();
      (e.currentTarget as HTMLElement).blur();
    }
  }
</script>

<form class="goto" onsubmit={commitMove}>
  <div class="head-row">
    <div class="seg" role="radiogroup" aria-label={t('goto.frameLabel')}>
      <button
        type="button"
        role="radio"
        aria-checked={frame === 'work'}
        class:on={frame === 'work'}
        onclick={() => {
          frame = 'work';
          syncFromCurrent();
        }}
      >
        {t('goto.frameWork')}
      </button>
      <button
        type="button"
        role="radio"
        aria-checked={frame === 'machine'}
        class:on={frame === 'machine'}
        onclick={() => {
          frame = 'machine';
          syncFromCurrent();
        }}
      >
        {t('goto.frameMachine')}
      </button>
    </div>
    <button class="btn quiet sm" type="button" onclick={syncFromCurrent} use:tip={t('goto.fillCurrentTip')}>
      {t('goto.fillCurrent')}
    </button>
  </div>

  <div class="fields">
    <label class="field">
      <span>X</span>
      <input
        class="input tabular"
        class:bad={boundsError !== null && (targetMachineX < 0 || targetMachineX > TABLE_X_MM || !Number.isFinite(parsedX))}
        type="text"
        inputmode="decimal"
        bind:value={draftX}
        onkeydown={onKeydown}
        aria-label="X (mm)"
      />
    </label>
    <label class="field">
      <span>Y</span>
      <input
        class="input tabular"
        class:bad={boundsError !== null && (targetMachineY < 0 || targetMachineY > TABLE_Y_MM || !Number.isFinite(parsedY))}
        type="text"
        inputmode="decimal"
        bind:value={draftY}
        onkeydown={onKeydown}
        aria-label="Y (mm)"
      />
    </label>
    <label class="field">
      <span>Z</span>
      <input
        class="input tabular"
        class:bad={boundsError !== null && (targetMachineZ < 0 || targetMachineZ > TABLE_Z_MM || !Number.isFinite(parsedZ))}
        type="text"
        inputmode="decimal"
        bind:value={draftZ}
        onkeydown={onKeydown}
        aria-label="Z (mm)"
      />
    </label>
  </div>

  <label class="safe-check" use:tip={t('goto.safeZTip')}>
    <input type="checkbox" bind:checked={safeZFirst} />
    <ShieldCheck size={12} />
    <span>{t('goto.safeZFirst')}</span>
  </label>

  {#if boundsError}
    <p class="err" role="alert">{boundsError}</p>
  {/if}

  <button class="btn" type="submit" disabled={disabled || boundsError !== null} use:tip={t('goto.submitTip')}>
    <Navigation size={13} />
    {t('goto.submit')}
  </button>
</form>

<style>
  .goto {
    display: grid;
    gap: 6px;
  }

  .head-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--s2);
  }

  .seg {
    display: flex;
    padding: 2px;
    gap: 2px;
    background: var(--segment-track);
    border: 1px solid var(--border);
    border-radius: var(--radius);
  }

  .seg button {
    border: 0;
    background: none;
    color: var(--text-muted);
    font-size: var(--fs-xs);
    padding: 2px 7px;
    border-radius: 3px;
  }

  .seg button.on {
    background: var(--bg-elevated);
    color: var(--text-primary);
    box-shadow: inset 0 0 0 1px var(--border);
  }

  .btn.sm {
    height: 24px;
    font-size: var(--fs-xs);
    padding: 0 6px;
  }

  .fields {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 5px;
  }

  .field {
    display: grid;
    gap: 2px;
  }

  .field span {
    font-size: var(--fs-xs);
    font-weight: 600;
    color: var(--text-muted);
  }

  .field input {
    width: 100%;
    text-align: right;
    font-size: var(--fs-sm);
    padding: 0 6px;
  }

  .field input.bad {
    border-color: var(--danger);
  }

  .safe-check {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font-size: var(--fs-xs);
    color: var(--text-secondary);
    cursor: pointer;
  }

  .err {
    margin: 0;
    font-size: var(--fs-xs);
    color: var(--danger-text);
  }
</style>
