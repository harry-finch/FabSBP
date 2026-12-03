<script lang="ts">
  // Îlot d'arrêts asymétriques (>= 40 px) et démarrage armé.
  // Pause et Stop/Abandon sont toujours en un clic sans modale de confirmation ;
  // Démarrer explique explicitement pourquoi il est bloqué (fichier manquant,
  // alarme, discordance Z0 Brut/Plateau, jog pendant pause, checks reprise).
  import { OctagonX, Pause, Play } from '@lucide/svelte';
  import { mock } from '../lib/mockMachine.svelte';
  import { t } from '../lib/i18n.svelte';
  import { tip } from '../lib/tip';

  const startLabel = $derived(mock.situation === 'paused' ? t('safety.resume') : t('safety.start'));

  const startBlockedReason = $derived.by(() => {
    if (mock.liveMode) {
      if (!mock.liveDryRunUnlocked) {
        return 'Mode manuel LEVEL 5 : activez « Exécution à vide (LEVEL 6) » dans le bouton V2xx en haut à droite.';
      }
      if (!mock.loadedJob) return t('safety.startBlockedNoFile');
      if (mock.situation === 'alarm') return t('safety.startBlockedAlarm');
      if (mock.envelopeOutOfBounds) return 'Le dessin sort du plateau 600 × 1200 mm depuis cette origine XY.';
      if (!mock.xOriginTrusted || !mock.yOriginTrusted || !mock.zRefTrusted) {
        return 'Définissez X0, Y0 et Z0 (haut en l’air, broche OFF, sans fraise) avant de lancer.';
      }
      return null;
    }
    if (!mock.loadedJob) return t('safety.startBlockedNoFile');
    if (mock.situation === 'alarm') return t('safety.startBlockedAlarm');
    if (mock.zSurfaceMismatch) return t('safety.startBlockedZMismatch');
    if (mock.preflightBlockers.length > 0) return mock.preflightBlockers[0];
    if (mock.envelopeOutOfBounds) return 'Le dessin sort du plateau 600 × 1200 mm depuis cette origine XY.';
    if (mock.joggedDuringPause) return t('safety.startBlockedIntervention');
    if (mock.scenario === 'recovery' && !mock.recoveryReady) return t('safety.startBlockedRecovery');
    if (!mock.xyHomed || !mock.xOriginTrusted || !mock.yOriginTrusted || !mock.zRefTrusted) {
      return t('safety.startBlockedSetup');
    }
    return null;
  });

  function onStart(e: MouseEvent) {
    (e.currentTarget as HTMLButtonElement).blur();
    mock.requestStartOrResume();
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
    use:tip={startBlockedReason ?? t('safety.startTip')}
    onclick={onStart}
  >
    <Play size={16} />
    {startLabel}
  </button>

  <p class="note" class:blocked={startBlockedReason !== null && mock.situation !== 'running'}>
    {mock.situation === 'running' ? t('safety.estopNote') : (startBlockedReason ?? t('safety.estopNote'))}
  </p>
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

  .note.blocked {
    color: var(--warning);
  }
</style>
