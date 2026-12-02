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
  import { made } from '../lib/figures';
  import { mock, WORKSHOP_JOBS } from '../lib/mockMachine.svelte';
  import { t } from '../lib/i18n.svelte';
  import { AlertTriangle, CheckCircle2, FileCode2, FolderOpen, RotateCcw, ShieldAlert, SlidersHorizontal } from '@lucide/svelte';

  const gantryFigure = made('gantry');
  const dustPins = [5, 6, 7, 8, 9, 10, 11, 12];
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
  <div class="doc-stage">
    <div class="card">
      <div class="card-head">
        <SlidersHorizontal size={16} />
        <div>
          <h2>{t('profile.title')}</h2>
          <p class="sub">{t('profile.subtitle')}</p>
        </div>
        <button class="btn primary ml" type="button" onclick={() => mock.selectScenario('setup')}>
          {t('profile.backBtn')}
        </button>
      </div>

      <div class="grid2">
        <div class="box">
          <h3>{t('profile.secGeom')}</h3>
          <dl class="kv">
            <dt>Contrôleur USB #1</dt><dd>CP210x COM6 (fw 222)</dd>
            <dt>Plateau réel (X × Y)</dt><dd class="tabular strong">600 × 1 200 mm</dd>
            <dt>Course Z</dt><dd class="tabular">152,4 mm</dd>
            <dt>Fins de course</dt><dd>X (IN2) + Y (IN3) NC · Z absent</dd>
            <dt>Platine palpage Z</dt><dd class="tabular">3,2 mm (IN1)</dd>
          </dl>
        </div>

        <div class="box">
          <h3>{t('profile.secSpindle')}</h3>
          <dl class="kv">
            <dt>Broche VFD</dt><dd>HSD AT/MT 1073-070 (18 000 tr/min)</dd>
            <dt>Liaison broche</dt><dd>COM7 SpindleControl + OUT1</dd>
          </dl>
          <div class="dust-cfg">
            <label class="cfg-row">
              <span>{t('profile.dustPinLabel')}</span>
              <select class="input" bind:value={mock.dustOutputPin}>
                {#each dustPins as pin (pin)}
                  <option value={pin}>OUT{pin}</option>
                {/each}
              </select>
            </label>
            <label class="cfg-check">
              <input type="checkbox" bind:checked={mock.dustAutoWithSpindle} />
              <span>{t('profile.dustAutoLabel')}</span>
            </label>
          </div>
        </div>
      </div>

      <div class="box warn-box">
        <h3>{t('profile.secPlaceholders')}</h3>
        <ul class="ph-list">
          <li><code>max_cut_feed_xy</code> — plafond coupe XY atelier à confirmer (M12/M16)</li>
          <li><code>max_cut_feed_z</code> — plafond plongée Z atelier à confirmer</li>
          <li><code>spindle.min_rpm</code> — régime minimal sûr variateur HSD à vérifier</li>
          <li><code>z_plate.approach_feed_mm_min</code> — vitesse d’approche palpage Z (M12.2)</li>
        </ul>
      </div>
    </div>
  </div>
{:else if mock.scenario === 'recovery'}
  <div class="doc-stage">
    <div class="card">
      <div class="rec-badge">
        <ShieldAlert size={14} />
        <span>{t('recovery.badge')}</span>
      </div>
      <h2>{t('recovery.title')}</h2>

      <div class="grid2">
        <div class="box">
          <dl class="kv">
            <dt>{t('recovery.lastEvent')}</dt>
            <dd class="mono">
              {mock.recoveryPlan ? `E${String(mock.recoveryPlan.resume_event_id).padStart(6, '0')}` : 'E001890'}
            </dd>
            <dt>{t('recovery.sourceLine')}</dt>
            <dd class="tabular">
              {mock.recoveryPlan?.resume_source_line ?? 1942} ({mock.loadedJob?.name ?? 'tr9.sbp'})
            </dd>
            <dt>{t('recovery.entryPoint')}</dt>
            <dd class="ok-txt">{mock.recoveryPlan ? mock.recoveryPlan.strategy : 'R017'}</dd>
          </dl>
          {#if mock.recoveryPlan && mock.recoveryPlan.reentry_steps.length > 0}
            <ol class="reentry-list">
              {#each mock.recoveryPlan.reentry_steps as step (step.order)}
                <li>{step.description}</li>
              {/each}
            </ol>
          {:else}
            <p class="sub mt">{t('recovery.entryDetail')}</p>
          {/if}
        </div>

        <div class="box">
          <h3>{t('recovery.checksTitle')}</h3>
          <div class="checks">
            <label class="chk"><input type="checkbox" bind:checked={mock.recoveryChecks.tool} /><span>{t('recovery.checkTool')}</span></label>
            <label class="chk"><input type="checkbox" bind:checked={mock.recoveryChecks.stock} /><span>{t('recovery.checkStock')}</span></label>
            <label class="chk"><input type="checkbox" bind:checked={mock.recoveryChecks.rehome} /><span>{t('recovery.checkRehome')}</span></label>
            <label class="chk"><input type="checkbox" bind:checked={mock.recoveryChecks.clearPath} /><span>{t('recovery.checkClear')}</span></label>
          </div>
        </div>
      </div>

      <div class="rec-actions">
        <button
          class="btn primary safety-start"
          type="button"
          disabled={!mock.recoveryReady}
          onclick={() => mock.completeGuidedRecovery()}
        >
          <CheckCircle2 size={15} />
          {t('recovery.submitBtn')}
        </button>
      </div>
    </div>
  </div>
{:else}
  <div class="canvas-col">
    {#if mock.situation === 'paused' && mock.joggedDuringPause}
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
    {/if}
    <ToolpathCanvas />
    <ProgressFooter />
  </div>
{/if}

<style>
  .canvas-col {
    display: grid;
    grid-template-rows: 1fr auto;
    gap: var(--s2);
    height: 100%;
    min-height: 0;
  }

  .canvas-col:has(.intervention-banner) {
    grid-template-rows: auto 1fr auto;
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

  .card-head {
    display: flex;
    align-items: flex-start;
    gap: var(--s3);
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

  .warn-box {
    border-color: var(--warning-border);
    background: var(--warning-tint);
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
  .kv dd.strong { font-weight: 700; color: var(--accent-text); }
  .kv dd.mono { font-family: var(--mono); }
  .kv dd.ok-txt { font-weight: 700; color: var(--success); }

  .dust-cfg {
    margin-top: var(--s3);
    padding-top: var(--s2);
    border-top: 1px solid var(--divider);
    display: grid;
    gap: var(--s2);
  }

  .cfg-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--s2);
    font-size: var(--fs-sm);
  }

  .cfg-check,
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

  .ph-list {
    margin: 0;
    padding-left: 18px;
    display: grid;
    gap: 4px;
    font-size: var(--fs-sm);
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
