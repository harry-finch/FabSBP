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
  // `null` = suit en direct la position réelle (`$derived`) ; chaîne = valeur en cours de saisie.
  let customX = $state<string | null>(null);
  let customY = $state<string | null>(null);
  let customZ = $state<string | null>(null);

  const disabled = $derived(mock.situation === 'running' || mock.situation === 'alarm');

  const curX = $derived(frame === 'work' ? mock.workX : mock.machineX);
  const curY = $derived(frame === 'work' ? mock.workY : mock.machineY);
  const curZ = $derived(frame === 'work' ? mock.workZ : mock.machineZ);

  const displayX = $derived(customX ?? curX.toFixed(2));
  const displayY = $derived(customY ?? curY.toFixed(2));
  const displayZ = $derived(customZ ?? curZ.toFixed(2));

  function syncFromCurrent() {
    customX = null;
    customY = null;
    customZ = null;
  }

  const parsedX = $derived(Number(displayX.replace(',', '.')));
  const parsedY = $derived(Number(displayY.replace(',', '.')));
  const parsedZ = $derived(Number(displayZ.replace(',', '.')));

  const deltaX = $derived(Number.isFinite(parsedX) ? parsedX - curX : 0);
  const deltaY = $derived(Number.isFinite(parsedY) ? parsedY - curY : 0);
  const deltaZ = $derived(Number.isFinite(parsedZ) ? parsedZ - curZ : 0);

  const targetMachineX = $derived(frame === 'work' ? parsedX + mock.originOffsetX : parsedX);
  const targetMachineY = $derived(frame === 'work' ? parsedY + mock.originOffsetY : parsedY);
  const targetMachineZ = $derived(frame === 'work' ? parsedZ + mock.originOffsetZ : parsedZ);

  const boundsError = $derived.by(() => {
    if (!Number.isFinite(parsedX) || !Number.isFinite(parsedY) || !Number.isFinite(parsedZ)) {
      return t('goto.errInvalid');
    }
    // En mode réel : vérifier les butées absolues XY uniquement si XY est référencé,
    // et la borne Z >= 0 uniquement si Z0 est établi (pas de fin de course Z sur cette PRS).
    if (mock.liveMode) {
      if (mock.xyHomed) {
        if (targetMachineX < -0.05 || targetMachineX > TABLE_X_MM + 0.05) {
          return t('goto.errX', { max: String(TABLE_X_MM) });
        }
        if (targetMachineY < -0.05 || targetMachineY > TABLE_Y_MM + 0.05) {
          return t('goto.errY', { max: String(TABLE_Y_MM) });
        }
      } else {
        if (Math.abs(targetMachineX - mock.machineX) > TABLE_X_MM) return t('goto.errX', { max: String(TABLE_X_MM) });
        if (Math.abs(targetMachineY - mock.machineY) > TABLE_Y_MM) return t('goto.errY', { max: String(TABLE_Y_MM) });
      }
      if (mock.zRefTrusted) {
        if (targetMachineZ < -0.05 || targetMachineZ > TABLE_Z_MM + 0.05) {
          return t('goto.errZ', { max: String(TABLE_Z_MM) });
        }
      } else if (Math.abs(targetMachineZ - mock.machineZ) > TABLE_Z_MM) {
        return t('goto.errZ', { max: String(TABLE_Z_MM) });
      }
      return null;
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
    const tx = parsedX;
    const ty = parsedY;
    const tz = parsedZ;
    syncFromCurrent();
    if (document.activeElement instanceof HTMLElement) {
      document.activeElement.blur();
    }
    mock.goToCoordinates(frame, tx, ty, tz, safeZFirst);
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
        value={displayX}
        oninput={(e) => (customX = e.currentTarget.value)}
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
        value={displayY}
        oninput={(e) => (customY = e.currentTarget.value)}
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
        value={displayZ}
        oninput={(e) => (customZ = e.currentTarget.value)}
        onkeydown={onKeydown}
        aria-label="Z (mm)"
      />
    </label>
  </div>

  <p class="delta-preview tabular">
    ΔX {deltaX >= 0 ? '+' : ''}{deltaX.toFixed(2)} · ΔY {deltaY >= 0 ? '+' : ''}{deltaY.toFixed(2)} · ΔZ {deltaZ >= 0 ? '+' : ''}{deltaZ.toFixed(2)} mm
  </p>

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

  .delta-preview {
    margin: 0;
    font-size: var(--fs-xs);
    color: var(--text-muted);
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
