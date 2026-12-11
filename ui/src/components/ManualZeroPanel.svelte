<script lang="ts">
  // Panneau compact des origines : référencement XY (IN2/IN3), pose séparée X0/Y0,
  // choix de surface Z0 (Dessus du brut vs Plateau / martyr), Z0 manuel / Palper Z
  // et position changement d'outil. L'état détaillé des capteurs est en mode Expert (panneau droit).
  import { AlertTriangle, BookOpen, Bookmark, Crosshair, Home, Navigation, Target, Trash2, Wrench } from '@lucide/svelte';
  import Disclosure from './Disclosure.svelte';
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
  let presetName = $state('');
  const canSavePreset = $derived(
    !disabled && mock.xyHomed && mock.xOriginTrusted && mock.yOriginTrusted,
  );
  const canApplyPreset = $derived(
    !disabled && mock.situation !== 'paused' && mock.xyHomed,
  );

  function isPresetActive(preset: { machine_x_mm: number; machine_y_mm: number }): boolean {
    return (
      mock.xOriginTrusted &&
      mock.yOriginTrusted &&
      Math.abs(mock.originOffsetX - preset.machine_x_mm) < 0.05 &&
      Math.abs(mock.originOffsetY - preset.machine_y_mm) < 0.05
    );
  }

  function provenanceLabel(prov?: 'live_machine' | 'simulated' | 'legacy_unverified'): string {
    if (prov === 'live_machine') return 'Machine';
    if (prov === 'simulated') return 'Simulation';
    return 'Provenance à confirmer';
  }

  async function saveCurrentPreset() {
    const label = presetName.trim() || mock.loadedJob?.name || 'Gabarit atelier';
    await mock.saveWorkOriginPreset(label);
    presetName = '';
  }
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
  <div
    class="focus-group"
    data-reveal-target="homing_xy"
    class:highlighted={panelPrefs.highlightTarget === 'homing_xy'}
    bind:this={homeEl}
  >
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

  <div
    class="focus-group xy-btns"
    data-reveal-target="xy_origin"
    class:highlighted={panelPrefs.highlightTarget === 'xy_origin'}
    bind:this={xyEl}
  >
    <button class="btn" type="button" {disabled} onclick={() => mock.setManualZero('x')} use:tip={t('zero.x0Tip')}>
      <Crosshair size={13} />{t('zero.setX0')}
    </button>
    <button class="btn" type="button" {disabled} onclick={() => mock.setManualZero('y')} use:tip={t('zero.y0Tip')}>
      <Crosshair size={13} />{t('zero.setY0')}
    </button>
  </div>

  <!-- Repères XY mémorisés (R-029 : restauration explicite après XY Home, sans jamais toucher Z0) -->
  <Disclosure
    id="work-origin-presets"
    label={`Repères XY mémorisés (${mock.workOriginPresets.length})`}
  >
    {#if mock.workOriginStoreError}
      <div class="op-err" role="alert">{mock.workOriginStoreError}</div>
    {/if}

    <div class="preset-save-row">
      <input
        class="preset-input"
        type="text"
        placeholder={mock.loadedJob?.name ?? 'Nom du gabarit / butée'}
        bind:value={presetName}
        disabled={!canSavePreset || mock.workOriginStoreError !== null}
      />
      <button
        class="btn sm"
        type="button"
        disabled={!canSavePreset || mock.workOriginStoreError !== null}
        onclick={() => void saveCurrentPreset()}
        use:tip={canSavePreset
          ? 'Mémoriser X0/Y0 actuel en coordonnées machine absolues (Z0 non enregistré)'
          : 'Référencement XY (IN2/IN3) et X0/Y0 requis avant de mémoriser'}
      >
        <Bookmark size={12} />Mémoriser
      </button>
    </div>

    {#if mock.workOriginPresets.length > 0}
      <div class="preset-list">
        {#each mock.workOriginPresets as preset (preset.id)}
          {@const matchesFile =
            mock.loadedJob !== null && preset.source_file === mock.loadedJob.name}
          {@const activeNow = isPresetActive(preset)}
          {@const blockedSimOnLive = mock.liveMode && preset.provenance === 'simulated'}
          {@const otherProfile =
            preset.profile_id !== undefined &&
            preset.profile_id !== null &&
            preset.profile_id !== mock.activeProfileId}
          <div class="preset-item" class:matches={matchesFile} class:active-preset={activeNow}>
            <div class="preset-meta">
              <strong>
                {preset.name}
                {#if activeNow}
                  <span class="prov-tag ok">Actif</span>
                {/if}
              </strong>
              <span class="tabular">
                X {preset.machine_x_mm.toFixed(1)} · Y {preset.machine_y_mm.toFixed(1)} mm
              </span>
            </div>
            <div class="preset-tags">
              <span
                class="prov-tag"
                class:warn={blockedSimOnLive || preset.provenance === 'legacy_unverified' || !preset.provenance}
              >
                {provenanceLabel(preset.provenance)}
              </span>
              {#if otherProfile}
                <span class="prov-tag warn">Profil : {preset.profile_id}</span>
              {/if}
            </div>
            <div class="preset-actions">
              <button
                class="btn sm"
                type="button"
                disabled={!canApplyPreset || blockedSimOnLive}
                onclick={() => void mock.applyWorkOriginPreset(preset.id)}
                use:tip={blockedSimOnLive
                  ? 'Repère enregistré en simulation : non restaurable sur la machine réelle'
                  : canApplyPreset
                    ? 'Restaurer uniquement X0/Y0 sans déplacer la machine (Z0 reste inchangé)'
                    : 'Effectuez d’abord le référencement XY (IN2/IN3)'}
              >
                Restaurer XY
              </button>
              <button
                class="btn quiet icon"
                type="button"
                disabled={mock.workOriginStoreError !== null}
                onclick={() => void mock.deleteWorkOriginPreset(preset.id)}
                use:tip={'Supprimer ce repère'}
                aria-label={'Supprimer ce repère'}
              >
                <Trash2 size={12} />
              </button>
            </div>
          </div>
        {/each}
      </div>
    {:else if !mock.workOriginStoreError}
      <p class="preset-empty">Aucun repère XY mémorisé. Z0 reste toujours posé séparément.</p>
    {/if}

    <!-- Bouton unique et univoque de vérification de l'origine ACTIVE en SafeZ (exige Z0 valide, `AUD-008`). -->
    <button
      class="btn sm full verify-active-btn"
      type="button"
      disabled={!mock.canVerifyActiveOrigin}
      onclick={() => mock.verifyActiveOriginAtSafeZ()}
      use:tip={!mock.zRefTrusted
        ? 'Posez et validez d’abord Z0 avant de vérifier en SafeZ'
        : !mock.xyHomed || !mock.xOriginTrusted || !mock.yOriginTrusted
          ? 'Référencement XY et origine X0/Y0 requis avant de vérifier'
          : `Déplacer vers l’origine active X=${mock.originOffsetX.toFixed(1)}, Y=${mock.originOffsetY.toFixed(1)} mm en SafeZ`}
    >
      <Navigation size={12} />
      Vérifier l’origine active ({mock.originOffsetX.toFixed(1)}, {mock.originOffsetY.toFixed(1)} mm · SafeZ)
    </button>
  </Disclosure>

  <!-- 2. Référence Z0 : choix surface Brut / Plateau + Z0 manuel / Palper Z -->
  <div
    class="focus-group z-group"
    data-reveal-target="z_reference"
    class:highlighted={panelPrefs.highlightTarget === 'z_reference'}
    class:z-warn={mock.zSurfaceMismatch || !mock.zRefTrusted}
    bind:this={zEl}
  >
    <div class="surface-pick" role="radiogroup" aria-label={t('zero.surfaceLabel')}>
      {#each [['stock_top', t('zero.surfaceStock')], ['spoilboard', t('zero.surfaceSpoilboard')]] as [val, lbl] (val)}
        <button
          type="button"
          role="radio"
          aria-checked={mock.selectedZSurface === val}
          class:on={mock.selectedZSurface === val}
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
        disabled={!mock.canProbeZ}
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

  .preset-save-row {
    display: flex;
    gap: 5px;
    align-items: center;
  }

  .preset-input {
    flex: 1;
    min-width: 0;
    height: 26px;
    padding: 0 7px;
    border-radius: var(--radius);
    border: 1px solid var(--border);
    background: var(--bg-control);
    color: var(--text-primary);
    font-size: var(--fs-xs);
  }

  .preset-list {
    display: grid;
    gap: 5px;
  }

  .preset-item {
    display: grid;
    gap: 4px;
    padding: 6px 7px;
    border-radius: var(--radius);
    border: 1px solid var(--border);
    background: var(--bg-inset);
    font-size: var(--fs-xs);
  }

  .preset-item.matches {
    border-color: var(--accent);
    background: var(--accent-tint);
  }

  .preset-meta {
    display: flex;
    justify-content: space-between;
    gap: 6px;
    align-items: baseline;
  }

  .preset-meta strong {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .preset-actions {
    display: flex;
    gap: 4px;
    align-items: center;
  }

  .preset-empty {
    margin: 0;
    font-size: var(--fs-xs);
    color: var(--text-muted);
  }

  .preset-item.active-preset {
    border-color: var(--success-border);
  }

  .preset-tags {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
  }

  .prov-tag {
    display: inline-flex;
    align-items: center;
    padding: 1px 5px;
    border-radius: var(--radius);
    border: 1px solid var(--border);
    background: var(--neutral-tint);
    color: var(--text-secondary);
    font-size: 10px;
    font-weight: 600;
  }

  .prov-tag.ok {
    margin-left: 4px;
    border-color: var(--success-border);
    background: var(--success-tint);
    color: var(--success);
  }

  .prov-tag.warn {
    border-color: var(--warning-border);
    background: var(--warning-tint);
    color: var(--warning);
  }

  .verify-active-btn {
    margin-top: 4px;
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
