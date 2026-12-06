<script lang="ts">
  // Vues centrales dédiées aux 7 scénarios M7B dans la Variante A :
  // - Scénario 1 (empty) : figure Hairline 'gantry' + zone de dépôt .sbp
  // - Scénario 2 (profile) : assistant du profil machine 600×1200 mm & aspiration
  // - Scénario 6 (recovery) : carte de reprise guidée après incident
  // - Scénarios 3, 4, 5, 7 : canevas trajectoire 600×1200 + barre de progression
  //   (+ bandeau d'intervention manuelle pendant la pause si jog détecté).
  import Figure from './Figure.svelte';
  import ToolpathCanvas from './ToolpathCanvas.svelte';
  import ProgressFooter from './ProgressFooter.svelte';
  import ProfileManager from './ProfileManager.svelte';
  import type { ReentryStepDto } from '../lib/daemonClient.svelte';

  function formatEventId(id: number | null | undefined): string {
    if (id === null || id === undefined) return 'Aucun événement confirmé';
    return `E${String(id).padStart(6, '0')}`;
  }

  function formatReentryStep(step: ReentryStepDto): string {
    if (step === 'VerifyAndRestoreModalState') {
      return 'Vérifier et restaurer l’état modal (unités, vitesses, mode absolu)';
    }
    if ('RetractToSafeZ' in step) {
      return `Remonter au Z sécurité (${step.RetractToSafeZ.z_mm.toFixed(1)} mm)`;
    }
    if ('PositionXyAtSafeZ' in step) {
      const p = step.PositionXyAtSafeZ.target;
      return `Positionner XY au-dessus du point de reprise (X ${p.x.toFixed(2)}, Y ${p.y.toFixed(2)} mm à Z ${p.z.toFixed(1)} mm)`;
    }
    if ('RestartSpindleAndWait' in step) {
      return `Relancer la broche (${Math.round(step.RestartSpindleAndWait.rpm)} tr/min) et attendre la stabilisation`;
    }
    if ('ControlledPlungeToEntryZ' in step) {
      return `Plongée contrôlée vers Z d’entrée (${step.ControlledPlungeToEntryZ.z_mm.toFixed(2)} mm)`;
    }
    return String(step);
  }
  import WorkflowChecklist from './WorkflowChecklist.svelte';
  import { made } from '../lib/figures';
  import { mock, WORKSHOP_JOBS } from '../lib/mockMachine.svelte';
  import { t } from '../lib/i18n.svelte';
  import { AlertTriangle, CheckCircle2, FileCode2, FolderOpen, Pause, RotateCcw, ShieldAlert } from '@lucide/svelte';
  import type { DiagramKind } from './TechnicalDiagram.svelte';

  let { onOpenDiagram }: { onOpenDiagram: (kind: DiagramKind) => void } = $props();

  const gantryFigure = made('gantry');
  const knownPctLabel = $derived(mock.formatKnownProgress());
  const recoveryBadgeLabel = $derived(
    knownPctLabel ? t('recovery.badgeWithPct', { pct: knownPctLabel }) : t('recovery.badge'),
  );
  const pauseBannerTitle = $derived.by(() => {
    if (mock.pauseStatus === 'requested') return t('pause.requestedTitle');
    return knownPctLabel
      ? t('pause.confirmedAtTitle', { pct: knownPctLabel })
      : t('pause.confirmedTitle');
  });
  const pauseBannerDetail = $derived(
    mock.pauseStatus === 'requested' ? t('pause.requestedDetail') : t('pause.confirmedDetail'),
  );
</script>

{#if mock.scenario === 'empty'}
  <div class="empty-stage">
    <Figure figure={gantryFigure} label={t('figure.gantry')} surface="workspace" width={260} />
    <h2>{t('empty.title')}</h2>
    <p class="lead">{t('empty.subtitle')}</p>

    <div class="dropzone">
      <div class="drop-head">
        <FolderOpen size={15} />
        <span>{t('empty.dropHint')}</span>
        <button class="btn primary ml" type="button" onclick={() => void mock.openNativeSbpFile()}>
          <FolderOpen size={13} />Ouvrir un .sbp…
        </button>
      </div>
      <div class="sample-list">
        {#each WORKSHOP_JOBS as job (job.id)}
          <button class="sample-card" type="button" onclick={() => mock.loadJob(job)}>
            <FileCode2 size={15} />
            <div class="smeta">
              <strong>{job.name}</strong>
              <span class="tabular">
                {job.sizeXMm} × {job.sizeYMm} × {job.thicknessMm} mm ·
                {job.declaredZSurface === 'spoilboard' ? t('zero.surfaceSpoilboard') : t('zero.surfaceStock')}
              </span>
            </div>
          </button>
        {/each}
      </div>
    </div>
  </div>
{:else if mock.scenario === 'profile'}
  <ProfileManager />
{:else if mock.scenario === 'recovery'}
  <div class="doc-stage">
    <div class="card">
      {#if mock.recoveryRefusalReason}
        <div class="rec-badge refused">
          <ShieldAlert size={14} />
          <span>Reprise refusée · Journal incompatible</span>
        </div>
        <h2>Reprise impossible — identité modifiée</h2>
        <div class="refusal-box" role="alert">
          <AlertTriangle size={16} />
          <div>
            <strong>{mock.recoveryRefusalReason}</strong>
            {#if mock.recoveryJournalFile}
              <p class="sub">Journal inspecté : <span class="mono">{mock.recoveryJournalFile}</span></p>
            {/if}
            <p class="sub">
              Par sécurité, aucun contournement n’est possible : restaurez le fichier .sbp, le profil et le mode de contour d’origine, ou ignorez ce journal pour repartir à zéro.
            </p>
          </div>
        </div>
        <div class="rec-actions">
          <button class="btn" type="button" onclick={() => void mock.dismissInterruptedJournal()}>
            Ignorer ce journal et repartir à zéro
          </button>
          <button class="btn primary" type="button" disabled>
            <CheckCircle2 size={15} />
            Reprise bloquée
          </button>
        </div>
      {:else}
        <div class="rec-badge">
          <ShieldAlert size={14} />
          <span>{recoveryBadgeLabel}</span>
        </div>
        <h2>{t('recovery.title')}</h2>
        {#if mock.recoveryJournalFile}
          <p class="sub">Journal durable : <span class="mono">{mock.recoveryJournalFile}</span></p>
        {/if}

        <div class="grid2">
          <div class="box">
            <dl class="kv">
              <dt>{t('recovery.lastEvent')}</dt>
              <dd class="mono">
                {mock.recoveryPlan ? formatEventId(mock.recoveryPlan.last_confirmed_event) : 'E001890'}
              </dd>
              <dt>Reprendre à partir de</dt>
              <dd class="mono">
                {mock.recoveryPlan ? formatEventId(mock.recoveryPlan.resume_event_id) : 'E001891'}
              </dd>
              <dt>{t('recovery.sourceLine')}</dt>
              <dd class="tabular">
                {mock.recoveryPlan?.resume_source_line ?? 1942} ({mock.loadedJob?.name ?? 'tr9.sbp'})
              </dd>
              <dt>{t('recovery.entryPoint')}</dt>
              <dd class="ok-txt">
                {mock.recoveryPlan
                  ? mock.recoveryPlan.strategy === 'fast_resume'
                    ? 'Reprise rapide'
                    : 'Reprise guidée'
                  : 'R017'}
              </dd>
            </dl>
            {#if mock.recoveryPlan && mock.recoveryPlan.warnings.length > 0}
              <ul class="reentry-list">
                {#each mock.recoveryPlan.warnings as warning, wIdx (wIdx)}
                  <li>{warning}</li>
                {/each}
              </ul>
            {/if}
            {#if mock.recoveryPlan && mock.recoveryPlan.reentry_steps.length > 0}
              <ol class="reentry-list">
                {#each mock.recoveryPlan.reentry_steps as step, sIdx (sIdx)}
                  <li>{formatReentryStep(step)}</li>
                {/each}
              </ol>
            {:else}
              <p class="sub mt">{t('recovery.entryDetail')}</p>
            {/if}
          </div>

          <div class="box">
            <h3>{t('recovery.checksTitle')}</h3>
            {#if mock.liveMode}
              <p class="sub">
                Prérequis réels LEVEL 6 :
                XY {mock.xyHomed ? 'OK' : 'à faire'} ·
                X0/Y0 {mock.xOriginTrusted && mock.yOriginTrusted ? 'OK' : 'à faire'} ·
                Z0 {mock.zRefTrusted ? 'OK' : 'à faire'} ·
                {mock.liveDryRunUnlocked ? 'L6 déverrouillé' : 'L6 verrouillé'}
              </p>
            {/if}
            <div class="checks">
              <label class="chk"><input type="checkbox" bind:checked={mock.recoveryChecks.tool} /><span>{t('recovery.checkTool')}</span></label>
              <label class="chk"><input type="checkbox" bind:checked={mock.recoveryChecks.stock} /><span>{t('recovery.checkStock')}</span></label>
              <label class="chk"><input type="checkbox" bind:checked={mock.recoveryChecks.rehome} /><span>{t('recovery.checkRehome')}</span></label>
              <label class="chk"><input type="checkbox" bind:checked={mock.recoveryChecks.clearPath} /><span>{t('recovery.checkClear')}</span></label>
            </div>
          </div>
        </div>

        <div class="rec-actions">
          {#if mock.liveMode}
            <button class="btn" type="button" onclick={() => mock.selectScenario('setup')}>
              Retour au poste (refaire XY / Z0)
            </button>
            <button class="btn" type="button" onclick={() => void mock.dismissInterruptedJournal()}>
              Ignorer ce journal
            </button>
          {/if}
          <button
            class="btn primary safety-start"
            type="button"
            disabled={!mock.canCompleteGuidedRecovery}
            onclick={() => void mock.completeGuidedRecovery()}
          >
            <CheckCircle2 size={15} />
            {mock.liveMode ? 'Lancer la reprise guidée (à vide L6)' : t('recovery.submitBtn')}
          </button>
        </div>
      {/if}
    </div>
  </div>
{:else}
  <div class="canvas-col">
    <WorkflowChecklist {onOpenDiagram} />
    {#if mock.situation !== 'running' && mock.situation !== 'paused'}
      {#if mock.recoveryRefusalReason}
        <div class="refusal-banner" role="alert">
          <ShieldAlert size={16} />
          <div class="ib-copy">
            <strong>Reprise refusée ({mock.recoveryJournalFile ?? 'journal interrompu'})</strong>
            <span>{mock.recoveryRefusalReason}</span>
          </div>
          <button class="btn" type="button" onclick={() => void mock.dismissInterruptedJournal()}>
            Ignorer ce journal
          </button>
        </div>
      {:else if mock.recoveryPlan}
        <div class="intervention-banner" role="status">
          <RotateCcw size={16} />
          <div class="ib-copy">
            <strong>
              Tâche interrompue détectée ({mock.recoveryPlan.strategy === 'fast_resume' ? 'Reprise rapide' : 'Reprise guidée'})
            </strong>
            <span>
              Dernier événement confirmé : {formatEventId(mock.recoveryPlan.last_confirmed_event)} · reprise à partir de {formatEventId(mock.recoveryPlan.resume_event_id)} (ligne {mock.recoveryPlan.resume_source_line})
            </span>
          </div>
          <button class="btn" type="button" onclick={() => void mock.dismissInterruptedJournal()}>
            Ignorer
          </button>
          <button class="btn primary" type="button" onclick={() => mock.selectScenario('recovery')}>
            Ouvrir la reprise
          </button>
        </div>
      {/if}
    {/if}
    {#if mock.situation === 'paused'}
      {#if mock.joggedDuringPause}
        <div class="intervention-banner" role="alert">
          <AlertTriangle size={16} />
          <div class="ib-copy">
            <strong>{t('pause.interventionTitle')}</strong>
            <span>{t('pause.interventionText')}</span>
          </div>
          <button class="btn primary" type="button" onclick={() => mock.prepareResumeAfterIntervention()}>
            <RotateCcw size={13} />
            {t('pause.reentryBtn')}
          </button>
        </div>
      {:else}
        <div class="pause-state-banner" role="status">
          <Pause size={15} />
          <div class="ib-copy">
            <strong>{pauseBannerTitle}</strong>
            <span>{pauseBannerDetail}</span>
          </div>
        </div>
      {/if}
    {/if}
    <ToolpathCanvas />
    <ProgressFooter />
  </div>
{/if}

<style>
  .canvas-col {
    display: flex;
    flex-direction: column;
    gap: var(--s2);
    height: 100%;
    min-height: 0;
  }

  .canvas-col > :global(.canvas-wrap) {
    flex: 1;
    min-height: 0;
  }

  .intervention-banner {
    display: flex;
    align-items: center;
    gap: var(--s3);
    padding: var(--s2) var(--s3);
    background: var(--warning-tint);
    border: 1px solid var(--warning-border);
    border-radius: var(--radius-lg);
    color: var(--warning);
  }

  .refusal-banner {
    display: flex;
    align-items: center;
    gap: var(--s3);
    padding: var(--s2) var(--s3);
    background: var(--danger-tint);
    border: 1px solid var(--danger-border);
    border-radius: var(--radius-lg);
    color: var(--danger-text);
  }

  .rec-badge.refused {
    background: var(--danger-tint);
    border-color: var(--danger-border);
    color: var(--danger-text);
  }

  .refusal-box {
    display: flex;
    align-items: flex-start;
    gap: var(--s2);
    padding: var(--s3);
    background: var(--danger-tint);
    border: 1px solid var(--danger-border);
    border-radius: var(--radius);
    color: var(--danger-text);
  }

  .pause-state-banner {
    display: flex;
    align-items: center;
    gap: var(--s2);
    padding: 7px var(--s3);
    background: var(--warning-tint);
    border: 1px solid var(--warning-border);
    border-radius: var(--radius-lg);
    color: var(--warning);
  }

  .ib-copy {
    flex: 1;
    display: grid;
    gap: 2px;
    font-size: var(--fs-sm);
  }

  .ib-copy span {
    color: var(--text-primary);
    font-size: var(--fs-xs);
  }

  .empty-stage {
    display: grid;
    place-content: center;
    justify-items: center;
    gap: var(--s3);
    height: 100%;
    padding: var(--s4);
    text-align: center;
  }

  .empty-stage h2 {
    margin: 0;
    font-size: 16px;
  }

  .lead {
    margin: 0;
    max-width: 480px;
    color: var(--text-secondary);
    font-size: var(--fs-sm);
  }

  .dropzone {
    width: min(100%, 520px);
    padding: var(--s3);
    border: 1px dashed var(--border-strong);
    border-radius: var(--radius-lg);
    background: var(--bg-panel);
    display: grid;
    gap: var(--s2);
    text-align: left;
  }

  .drop-head {
    display: flex;
    align-items: center;
    gap: var(--s2);
    font-size: var(--fs-sm);
    color: var(--text-secondary);
  }

  .sample-list {
    display: grid;
    gap: 6px;
  }

  .sample-card {
    display: flex;
    align-items: center;
    gap: var(--s2);
    padding: var(--s2) var(--s3);
    background: var(--bg-elevated);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    text-align: left;
    color: var(--text-primary);
  }

  .sample-card:hover {
    border-color: var(--accent);
    background: var(--bg-hover);
  }

  .smeta {
    display: grid;
    gap: 2px;
    font-size: var(--fs-sm);
  }

  .smeta span {
    font-size: var(--fs-xs);
    color: var(--text-secondary);
  }

  .doc-stage {
    display: grid;
    align-content: start;
    height: 100%;
    overflow-y: auto;
    padding: var(--s2);
  }

  .card {
    display: grid;
    gap: var(--s3);
    padding: var(--s4);
    background: var(--bg-panel);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
  }

  .card h2 {
    margin: 0;
    font-size: 15px;
  }

  .card h3 {
    margin: 0 0 var(--s2);
    font-size: var(--fs-sm);
    color: var(--text-section);
    text-transform: uppercase;
    letter-spacing: 0.04em;
  }

  .sub {
    margin: 3px 0 0;
    font-size: var(--fs-sm);
    color: var(--text-secondary);
  }

  .mt {
    margin-top: var(--s2);
  }

  .reentry-list {
    margin: var(--s2) 0 0;
    padding-left: 18px;
    font-size: var(--fs-xs);
    color: var(--text-secondary);
    display: grid;
    gap: 3px;
  }

  .ml {
    margin-left: auto;
  }

  .grid2 {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(240px, 1fr));
    gap: var(--s3);
  }

  .box {
    padding: var(--s3);
    background: var(--bg-workspace);
    border: 1px solid var(--border);
    border-radius: var(--radius);
  }

  .kv {
    display: grid;
    grid-template-columns: 1fr auto;
    gap: 6px var(--s2);
    margin: 0;
    font-size: var(--fs-sm);
  }

  .kv dt { color: var(--text-secondary); }
  .kv dd { margin: 0; text-align: right; color: var(--text-primary); }
  .kv dd.mono { font-family: var(--mono); }
  .kv dd.ok-txt { font-weight: 700; color: var(--success); }

  .chk {
    display: flex;
    align-items: center;
    gap: var(--s2);
    font-size: var(--fs-sm);
    cursor: pointer;
  }

  .checks {
    display: grid;
    gap: var(--s2);
  }

  .rec-badge {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    width: fit-content;
    padding: 3px 9px;
    border-radius: var(--radius);
    background: var(--warning-tint);
    border: 1px solid var(--warning-border);
    color: var(--warning);
    font-size: var(--fs-xs);
    font-weight: 700;
  }

  .rec-actions {
    display: flex;
    justify-content: flex-end;
  }
</style>
