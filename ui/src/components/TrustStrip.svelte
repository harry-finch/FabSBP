<script lang="ts">
  // Pastilles de confiance physique séparées (XY Home, X0/Y0, Z0 Brut vs Plateau),
  // état broche HSD et bouton manuel d'activation/désactivation de l'aspiration
  // sur sortie contrôleur (OUT5 par défaut, configurable).
  import { AlertTriangle, CheckCircle2, CircleDashed, Fan, Power, SlidersHorizontal, Wind } from '@lucide/svelte';
  import { mock } from '../lib/mockMachine.svelte';
  import { panelPrefs } from '../lib/panelPrefs.svelte';
  import { t } from '../lib/i18n.svelte';
  import { tip } from '../lib/tip';

  let dustBtnEl = $state<HTMLElement | null>(null);

  const zSurfaceShort = $derived(
    mock.establishedZSurface === 'spoilboard' ? t('trust.zSurfaceSpoilboard') : t('trust.zSurfaceStock'),
  );

  const reqZSurfaceShort = $derived(
    mock.resolvedRequirements.required_z_surface === 'spoilboard'
      ? t('trust.zSurfaceSpoilboard')
      : t('trust.zSurfaceStock'),
  );

  const hasJobOverride = $derived(mock.activeJobOverride !== null);
  const compactProfileInPause = $derived(!mock.expertMode && mock.cockpitPhase === 'paused');

  // Libellé et info-bulle strictement honnêtes sur l'état de la broche (`AUD-003`, `AUD-007`).
  const spindlePill = $derived.by(() => {
    if (mock.liveMode) {
      if (mock.liveOutputsDisarmState === 'unconfirmed_unknown') {
        return {
          tone: 'bad' as const,
          label: t('trust.spindleUnconfirmed'),
          tip: t('trust.spindleLiveUnconfirmedTip'),
        };
      }
      if (mock.liveOutputsDisarmState === 'disarming') {
        return {
          tone: 'warn' as const,
          label: t('trust.spindleDisarming'),
          tip: t('trust.spindleLiveOffTip'),
        };
      }
      if (mock.liveOut1Active) {
        return {
          tone: 'info' as const,
          label:
            mock.spindleRpmConfirmed !== null
              ? t('trust.spindleOut1OnRpm', { rpm: String(mock.spindleRpmConfirmed) })
              : t('trust.spindleOut1OnNoRpm'),
          tip: t('trust.spindleLiveOnTip'),
        };
      }
      return {
        tone: 'neutral' as const,
        label: t('trust.spindleOut1OffUnmeasured'),
        tip: t('trust.spindleLiveOffTip'),
      };
    }
    if (mock.spindleRunning) {
      const rpm = mock.spindleRpmConfirmed ?? mock.livePreview?.spindle_rpm_programmed ?? null;
      return {
        tone: 'info' as const,
        label: rpm !== null ? t('trust.spindleSimOnRpm', { rpm: String(rpm) }) : t('trust.spindleOn'),
        tip: t('trust.spindleTip'),
      };
    }
    return {
      tone: 'neutral' as const,
      label: t('trust.spindleOff'),
      tip: t('trust.spindleTip'),
    };
  });

  $effect(() => {
    void panelPrefs.highlightNonce;
    if (panelPrefs.highlightTarget === 'dust' && dustBtnEl) {
      dustBtnEl.scrollIntoView({ behavior: 'smooth', block: 'nearest' });
    }
  });
</script>

<div class="trust-block">
  <div class="trust">
    <span class="pill" class:ok={mock.xyHomed} class:warn={!mock.xyHomed} use:tip={t('trust.xyHomeTip')}>
      {#if mock.xyHomed}<CheckCircle2 size={12} />{:else}<AlertTriangle size={12} />{/if}
      <span>{mock.xyHomed ? t('trust.xyHomed') : t('trust.xyUnhomed')}</span>
    </span>

    <span class="pill" class:ok={mock.xOriginTrusted} class:warn={!mock.xOriginTrusted} use:tip={t('trust.xyOriginTip')}>
      {#if mock.xOriginTrusted}<CheckCircle2 size={12} />{:else}<CircleDashed size={12} />{/if}
      <span>{mock.xOriginTrusted ? 'X0 OK' : 'X0 ?'}</span>
    </span>

    <span class="pill" class:ok={mock.yOriginTrusted} class:warn={!mock.yOriginTrusted} use:tip={t('trust.xyOriginTip')}>
      {#if mock.yOriginTrusted}<CheckCircle2 size={12} />{:else}<CircleDashed size={12} />{/if}
      <span>{mock.yOriginTrusted ? 'Y0 OK' : 'Y0 ?'}</span>
    </span>

    <span
      class="pill"
      class:ok={mock.zRefTrusted && !mock.zSurfaceMismatch}
      class:bad={!mock.zRefTrusted || mock.zSurfaceMismatch}
      use:tip={t('trust.zRefTip')}
    >
      {#if mock.zRefTrusted && !mock.zSurfaceMismatch}
        <CheckCircle2 size={12} />
        <span>Z0 : {zSurfaceShort}</span>
      {:else if mock.zSurfaceMismatch}
        <AlertTriangle size={12} />
        <span>Z0 : {zSurfaceShort}</span>
      {:else}
        <AlertTriangle size={12} />
        <span>{t('trust.zRefInvalid')}</span>
      {/if}
    </span>

    <span
      class="pill"
      class:info={spindlePill.tone === 'info'}
      class:warn={spindlePill.tone === 'warn'}
      class:bad={spindlePill.tone === 'bad'}
      use:tip={spindlePill.tip}
    >
      {#if spindlePill.tone === 'bad' || spindlePill.tone === 'warn'}
        <AlertTriangle size={12} />
      {:else if mock.spindleRunning}
        <Fan size={12} />
      {:else}
        <Power size={12} />
      {/if}
      <span>{spindlePill.label}</span>
    </span>
  </div>

  <!-- Commandes manuelles Aspiration (OUT5) et Broche (OUT1, confirmation obligatoire) -->
  <div class="aux-controls">
    <button
      class="aux-btn"
      class:active={mock.dustActive}
      class:highlighted={panelPrefs.highlightTarget === 'dust'}
      type="button"
      bind:this={dustBtnEl}
      disabled={mock.situation === 'alarm'}
      aria-pressed={mock.dustActive}
      use:tip={t('trust.dustTip', { pin: `OUT${mock.dustOutputPin}` })}
      onclick={() => mock.toggleDust()}
    >
      <Wind size={14} />
      <span class="dlabel">{t('trust.dustLabel')}</span>
      <span class="dstate">
        {mock.dustActive ? t('trust.stateOn') : t('trust.stateOff')}
      </span>
    </button>

    <button
      class="aux-btn spindle-btn"
      class:spindle-active={mock.spindleRunning}
      type="button"
      disabled={!mock.canToggleManualSpindle}
      aria-pressed={mock.spindleRunning}
      use:tip={mock.liveMode && !mock.liveSpindleUnlocked
        ? t('trust.spindleLockedLiveTip')
        : mock.spindleRunning
          ? t('trust.spindleStopTip')
          : t('trust.spindleStartTip')}
      onclick={() => void mock.toggleManualSpindle()}
    >
      {#if mock.spindleRunning}<Fan size={14} />{:else}<Power size={14} />{/if}
      <span class="dlabel">{t('trust.spindleLabel')}</span>
      <span class="dstate">
        {mock.liveMode && !mock.liveSpindleUnlocked
          ? t('trust.spindleLocked')
          : mock.spindleRunning
            ? t('trust.stateOn')
            : t('trust.stateOff')}
      </span>
    </button>
  </div>

  <!-- Résumé du profil actif : réduit en pause en mode Guidé (`R-038`). -->
  {#if compactProfileInPause}
    <div class="setup-summary compact" class:overridden={hasJobOverride}>
      <span class="ss-title">
        Profil : <strong>{mock.activeProfileId}</strong>
      </span>
      {#if hasJobOverride}
        <span class="ov-pill">Réglage temporaire</span>
      {/if}
    </div>
  {:else}
    <div class="setup-summary" class:overridden={hasJobOverride}>
      <div class="ss-head">
        <span class="ss-title">
          Profil : <strong>{mock.activeProfileId}</strong>
          <span class="tabular">· rév. {mock.activeProfileRevision}</span>
        </span>
        {#if hasJobOverride}
          <span class="ov-pill">Réglage temporaire</span>
        {/if}
        {#if mock.expertMode}
          <button
            type="button"
            class="ss-link"
            onclick={() => mock.selectScenario('profile')}
            use:tip={'Inspecter le profil machine ou ajuster des réglages temporaires'}
          >
            <SlidersHorizontal size={11} />Profil
          </button>
        {/if}
      </div>
      <div class="ss-reqs">
        <span>Z requis : <strong>{reqZSurfaceShort}</strong></span>
        <span>·</span>
        <span>Méthode : <strong>{mock.resolvedRequirements.required_z_method === 'motorized_z_plate' ? 'Platine Z' : 'Manuel'}</strong></span>
        {#if mock.resolvedRequirements.require_dust_extraction_ready}
          <span>·</span>
          <span>Aspi exigée</span>
        {/if}
      </div>
    </div>
  {/if}
</div>

<style>
  .trust-block {
    display: grid;
    gap: var(--s2);
  }

  .trust {
    display: flex;
    flex-wrap: wrap;
    gap: 5px;
  }

  .pill {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 3px 7px;
    border-radius: var(--radius);
    border: 1px solid var(--border);
    background: var(--neutral-tint);
    color: var(--text-secondary);
    font-size: var(--fs-xs);
    font-weight: 500;
    white-space: nowrap;
  }

  .pill.ok {
    background: var(--success-tint);
    border-color: var(--success-border);
    color: var(--success);
  }

  .pill.warn {
    background: var(--warning-tint);
    border-color: var(--warning-border);
    color: var(--warning);
  }

  .pill.bad {
    background: var(--danger-tint);
    border-color: var(--danger-border);
    color: var(--danger-text);
  }

  .pill.info {
    background: var(--info-tint);
    border-color: var(--border-strong);
    color: var(--info);
  }

  .aux-controls {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 6px;
  }

  .aux-btn {
    display: flex;
    align-items: center;
    gap: 6px;
    height: 32px;
    padding: 0 var(--s2);
    border-radius: var(--radius);
    border: 1px solid var(--border-strong);
    background: var(--bg-elevated);
    color: var(--text-primary);
    font-size: var(--fs-sm);
    font-weight: 500;
    width: 100%;
    min-width: 0;
    text-align: left;
  }

  .aux-btn:hover:not(:disabled) {
    background: var(--bg-hover);
  }

  .aux-btn.active {
    background: var(--info-tint);
    border-color: var(--info);
    color: var(--info);
  }

  .aux-btn.spindle-active {
    background: var(--warning-tint);
    border-color: var(--warning-border);
    color: var(--warning);
  }

  .aux-btn.highlighted {
    box-shadow: 0 0 0 2px var(--accent);
  }

  .aux-btn:disabled {
    opacity: 0.45;
    cursor: not-allowed;
  }

  .dlabel {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .dstate {
    flex: none;
    font-size: var(--fs-xs);
    font-weight: 600;
  }

  .setup-summary {
    display: grid;
    gap: 4px;
    padding: 6px 8px;
    border-radius: var(--radius);
    border: 1px solid var(--border);
    background: var(--bg-inset);
    font-size: var(--fs-xs);
  }

  .setup-summary.overridden {
    border-style: dashed;
    border-color: var(--accent);
    background: var(--accent-tint);
  }

  .setup-summary.compact {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 4px 8px;
  }

  .ss-head {
    display: flex;
    align-items: center;
    gap: 6px;
    flex-wrap: wrap;
  }

  .ss-title {
    color: var(--text-secondary);
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .ss-title strong {
    color: var(--text-primary);
  }

  .ov-pill {
    padding: 1px 6px;
    border-radius: 999px;
    background: var(--accent);
    color: #fff;
    font-size: 10px;
    font-weight: 600;
  }

  .ss-link {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 2px 6px;
    border-radius: var(--radius);
    border: 1px solid var(--border-strong);
    background: var(--bg-panel);
    color: var(--text-primary);
    font-size: 10.5px;
    font-weight: 600;
    cursor: pointer;
  }

  .ss-link:hover {
    background: var(--bg-hover);
  }

  .ss-reqs {
    display: flex;
    flex-wrap: wrap;
    gap: 5px;
    color: var(--text-secondary);
  }

  .ss-reqs strong {
    color: var(--text-primary);
  }
</style>
