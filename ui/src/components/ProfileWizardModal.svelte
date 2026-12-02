<script lang="ts">
  // Assistant guidé initial de création de `MachineProfile` TOML (`M9.3` / `R-025`).
  // 5 étapes courtes par tuiles visuelles, divulgation conditionnelle et schémas
  // techniques vectoriels (`fab-technical-diagram`), validation temps réel via `fabsbp-profile`.
  import Dialog from './Dialog.svelte';
  import TechnicalDiagram from './TechnicalDiagram.svelte';
  import { AlertTriangle, CheckCircle2, ChevronLeft, ChevronRight, Sparkles } from '@lucide/svelte';
  import { daemon } from '../lib/daemonClient.svelte';
  import {
    confirmed,
    createStarterProfile,
    placeholder,
    validateProfileOfflineFallback,
    type DustMode,
    type MachineProfileDto,
    type ProfileDocumentDto,
    type ProfileSummaryDto,
    type ProfileValidationDto,
    type SpindleKind,
    type ZMethod,
    type ZSurface,
  } from '../lib/profileTypes';

  let {
    onclose,
    oncreated,
  }: {
    onclose: () => void;
    oncreated: (doc: ProfileDocumentDto, list: ProfileSummaryDto[]) => void;
  } = $props();

  const STEPS = [
    { id: 0, label: '1. Machine' },
    { id: 1, label: '2. Plateau' },
    { id: 2, label: '3. Capteurs & Z' },
    { id: 3, label: '4. Broche & aspi' },
    { id: 4, label: '5. Validation' },
  ] as const;

  let step = $state(0);
  let draft = $state<MachineProfileDto>(createStarterProfile('shopbot-atelier-perso', 'ShopBot PRS — Atelier'));
  let validation = $state<ProfileValidationDto>({ is_valid: true, errors: [], placeholder_fields: [] });
  let saving = $state(false);
  let saveError = $state<string | null>(null);
  let dustPinChoice = $state(5);

  const bedPresets = [
    { id: 'prs-atelier', label: 'PRS Atelier (600 × 1 200)', x: 600, y: 1200, z: 152.4, desc: 'Course utile mesurée atelier' },
    { id: 'prs-4848', label: 'PRS 48×48 (1 219 × 1 219)', x: 1219.2, y: 1219.2, z: 152.4, desc: 'Format standard 4×4 pieds' },
    { id: 'prs-9648', label: 'PRS 96×48 (2 438 × 1 219)', x: 2438.4, y: 1219.2, z: 152.4, desc: 'Grand plateau 8×4 pieds' },
  ];

  function applyBedPreset(x: number, y: number, z: number) {
    draft.capabilities.envelope_mm.x_max_mm = confirmed(x);
    draft.capabilities.envelope_mm.y_max_mm = confirmed(y);
    draft.capabilities.envelope_mm.z_travel_mm = confirmed(z);
  }

  function setSwitchMode(mode: 'xy_only' | 'xyz' | 'none') {
    draft.workshop.homing.x_has_switch = mode !== 'none';
    draft.workshop.homing.y_has_switch = mode !== 'none';
    draft.workshop.homing.z_has_switch = mode === 'xyz';
    draft.workshop.homing.x_input_pin = mode !== 'none' ? confirmed(2) : null;
    draft.workshop.homing.y_input_pin = mode !== 'none' ? confirmed(3) : null;
    draft.workshop.homing.z_input_pin = mode === 'xyz' ? confirmed(4) : null;
    draft.workflow.require_xy_homing = mode !== 'none';
  }

  function switchMode(): 'xy_only' | 'xyz' | 'none' {
    if (draft.workshop.homing.x_has_switch && draft.workshop.homing.y_has_switch) {
      return draft.workshop.homing.z_has_switch ? 'xyz' : 'xy_only';
    }
    return 'none';
  }

  function setZPlateEnabled(enabled: boolean) {
    if (enabled) {
      draft.workshop.z_plate = {
        enabled: true,
        thickness_mm: confirmed(3.2),
        input_pin: confirmed(1),
        approach_feed_mm_min: placeholder(300, 'Vitesse d’approche palpage Z à confirmer en atelier'),
      };
      draft.workflow.default_z_method = 'motorized_z_plate';
    } else {
      draft.workshop.z_plate = null;
      if (draft.workflow.default_z_method === 'motorized_z_plate') {
        draft.workflow.default_z_method = 'manual_shim_or_paper';
      }
    }
  }

  function setSpindleKind(kind: SpindleKind) {
    draft.capabilities.spindle.kind = kind;
    draft.capabilities.spindle.speed_controlled_by_software = kind === 'vfd';
    draft.capabilities.spindle.start_output_pin = kind === 'manual_router' ? null : confirmed(1);
    if (kind === 'vfd') {
      draft.capabilities.spindle.min_rpm = placeholder(6000, 'Régime minimal sûr variateur VFD à vérifier');
      draft.capabilities.spindle.max_rpm = confirmed(18000);
    } else {
      draft.capabilities.spindle.min_rpm = confirmed(10000);
      draft.capabilities.spindle.max_rpm = confirmed(24000);
    }
  }

  function setDustMode(mode: DustMode) {
    draft.workshop.dust_extraction.mode = mode;
    draft.workshop.dust_extraction.wired = mode !== 'manual';
    draft.workshop.dust_extraction.output_pin = mode === 'manual' ? confirmed(dustPinChoice) : confirmed(dustPinChoice);
    draft.workshop.dust_extraction.input_pin =
      mode === 'input_feedback' || mode === 'relay_with_feedback'
        ? placeholder(6, 'Entrée capteur aspiration à confirmer au câblage')
        : null;
  }

  function updateDustPin(pin: number) {
    dustPinChoice = pin;
    draft.workshop.dust_extraction.output_pin = confirmed(pin);
  }

  function setDefaultZSurface(surface: ZSurface) {
    draft.workflow.default_z_surface = surface;
  }

  function setDefaultZMethod(method: ZMethod) {
    draft.workflow.default_z_method = method;
  }

  async function refreshValidation() {
    saveError = null;
    if (daemon.isTauri) {
      try {
        validation = await daemon.validateProfile(draft);
        return;
      } catch {
        // Fallback local si démon momentanément indisponible.
      }
    }
    validation = validateProfileOfflineFallback(draft);
  }

  $effect(() => {
    if (step === 4) {
      void refreshValidation();
    }
  });

  async function submitProfile() {
    saving = true;
    saveError = null;
    try {
      if (daemon.isTauri) {
        const res = await daemon.saveProfile(draft, true, true);
        if (!res.ok) {
          validation = res.validation;
          saveError = res.message;
          return;
        }
        oncreated(res.document, res.list);
        onclose();
        return;
      }
      const val = validateProfileOfflineFallback(draft);
      validation = val;
      if (!val.is_valid) {
        saveError = val.errors.map((e) => `[${e.code}] ${e.message}`).join(' ; ');
        return;
      }
      const fakeDoc: ProfileDocumentDto = {
        path: `profiles/${draft.id}.toml`,
        profile: $state.snapshot(draft),
        validation: val,
        toml_preview: `# Aperçu navigateur hors démon\nid = "${draft.id}"\nname = "${draft.name}"`,
      };
      oncreated(fakeDoc, [
        {
          id: draft.id,
          name: draft.name,
          revision: 1,
          path: fakeDoc.path,
          lifecycle_stage: draft.lifecycle.stage,
          is_valid: true,
          placeholder_count: val.placeholder_fields.length,
          is_active: true,
        },
      ]);
      onclose();
    } catch (err) {
      saveError = err instanceof Error ? err.message : String(err);
    } finally {
      saving = false;
    }
  }
</script>

<Dialog title="Assistant de création de profil machine" width={720} {onclose}>
  <!-- Barre de progression en 5 étapes -->
  <nav class="steps" aria-label="Étapes de l’assistant">
    {#each STEPS as s (s.id)}
      <button
        type="button"
        class="step-pill"
        class:active={step === s.id}
        class:done={step > s.id}
        onclick={() => (step = s.id)}
      >
        {s.label}
      </button>
    {/each}
  </nav>

  {#if step === 0}
    <div class="pane">
      <p class="hint">
        Donnez un nom clair à votre machine. FabSBP créera un fichier <code>.toml</code> versionné dans
        <code>profiles/</code> sans vous faire éditer de configuration à la main.
      </p>
      <div class="field-grid">
        <label class="field">
          <span>Nom affiché</span>
          <input class="input" type="text" bind:value={draft.name} placeholder="ShopBot PRS — Atelier" />
        </label>
        <label class="field">
          <span>Identifiant fichier (.toml)</span>
          <input class="input mono" type="text" bind:value={draft.id} placeholder="shopbot-prs-atelier-2" />
        </label>
      </div>

      <h3>Famille de contrôleur</h3>
      <div class="tile-grid">
        <button
          type="button"
          class="tile"
          class:selected={draft.capabilities.controller_family === 'shopbot-v2xx-fw222-cp210x'}
          onclick={() => (draft.capabilities.controller_family = 'shopbot-v2xx-fw222-cp210x')}
        >
          <strong>ShopBot V2xx · CP210x</strong>
          <span>Carte contrôleur ShopBot USB (fw 222, VID 10C4 / PID 83C4)</span>
        </button>
        <button
          type="button"
          class="tile"
          class:selected={draft.capabilities.controller_family === 'shopbot-v2xx-generic'}
          onclick={() => (draft.capabilities.controller_family = 'shopbot-v2xx-generic')}
        >
          <strong>ShopBot V2xx (générique)</strong>
          <span>Autre variante V2xx avec liaison série / USB</span>
        </button>
      </div>
    </div>
  {:else if step === 1}
    <div class="pane">
      <p class="hint">
        Choisissez un gabarit ou saisissez la course utile réelle mesurée sur votre plateau (les bornes logicielles
        empêchent tout jog ou job hors de cette enveloppe).
      </p>

      <div class="tile-grid cols3">
        {#each bedPresets as preset (preset.id)}
          <button
            type="button"
            class="tile"
            class:selected={draft.capabilities.envelope_mm.x_max_mm.value === preset.x &&
              draft.capabilities.envelope_mm.y_max_mm.value === preset.y}
            onclick={() => applyBedPreset(preset.x, preset.y, preset.z)}
          >
            <strong>{preset.label}</strong>
            <span>{preset.desc}</span>
          </button>
        {/each}
      </div>

      <div class="field-grid cols3">
        <label class="field">
          <span>Course X max (mm)</span>
          <input class="input tabular" type="number" step="1" bind:value={draft.capabilities.envelope_mm.x_max_mm.value} />
        </label>
        <label class="field">
          <span>Course Y max (mm)</span>
          <input class="input tabular" type="number" step="1" bind:value={draft.capabilities.envelope_mm.y_max_mm.value} />
        </label>
        <label class="field">
          <span>Course Z (mm)</span>
          <input class="input tabular" type="number" step="0.1" bind:value={draft.capabilities.envelope_mm.z_travel_mm.value} />
        </label>
      </div>

      <div class="diag-box">
        <TechnicalDiagram kind="axes" />
      </div>
    </div>
  {:else if step === 2}
    <div class="pane">
      <h3>Capteurs de fin de course</h3>
      <div class="tile-grid cols3">
        <button type="button" class="tile" class:selected={switchMode() === 'xy_only'} onclick={() => setSwitchMode('xy_only')}>
          <strong>XY seuls (sans Z)</strong>
          <span>Fins de course inductifs X (IN2) + Y (IN3), Z sans capteur</span>
        </button>
        <button type="button" class="tile" class:selected={switchMode() === 'xyz'} onclick={() => setSwitchMode('xyz')}>
          <strong>X, Y et Z haut</strong>
          <span>Capteurs sur les 3 axes (futur fin de course Z)</span>
        </button>
        <button type="button" class="tile" class:selected={switchMode() === 'none'} onclick={() => setSwitchMode('none')}>
          <strong>Aucun capteur</strong>
          <span>Référencement manuel uniquement</span>
        </button>
      </div>

      <h3>Platine de palpage Z</h3>
      <div class="tile-grid">
        <button
          type="button"
          class="tile"
          class:selected={Boolean(draft.workshop.z_plate?.enabled)}
          onclick={() => setZPlateEnabled(true)}
        >
          <strong>Platine Z présente (recommandé)</strong>
          <span>Contact sur entrée contrôleur (ex. IN1 · épaisseur 3,2 mm)</span>
        </button>
        <button
          type="button"
          class="tile"
          class:selected={!draft.workshop.z_plate?.enabled}
          onclick={() => setZPlateEnabled(false)}
        >
          <strong>Pas de platine Z</strong>
          <span>Réglage Z0 manuel au papier ou à la cale</span>
        </button>
      </div>

      {#if draft.workshop.z_plate?.enabled}
        <div class="field-grid cols3">
          <label class="field">
            <span>Épaisseur platine (mm)</span>
            <input class="input tabular" type="number" step="0.05" bind:value={draft.workshop.z_plate.thickness_mm.value} />
          </label>
          <label class="field">
            <span>Entrée contrôleur (IN)</span>
            <input class="input tabular" type="number" min="1" max="12" bind:value={draft.workshop.z_plate.input_pin.value} />
          </label>
          <label class="field">
            <span>Approche Z (mm/min · prov.)</span>
            <input class="input tabular" type="number" step="10" bind:value={draft.workshop.z_plate.approach_feed_mm_min.value} />
          </label>
        </div>
        <div class="diag-box">
          <TechnicalDiagram kind="z_plate" />
        </div>
      {/if}
    </div>
  {:else if step === 3}
    <div class="pane">
      <h3>Type de broche</h3>
      <div class="tile-grid cols3">
        <button
          type="button"
          class="tile"
          class:selected={draft.capabilities.spindle.kind === 'vfd'}
          onclick={() => setSpindleKind('vfd')}
        >
          <strong>Broche VFD (HSD)</strong>
          <span>Pilotage vitesse COM7 + marche OUT1</span>
        </button>
        <button
          type="button"
          class="tile"
          class:selected={draft.capabilities.spindle.kind === 'relay_router'}
          onclick={() => setSpindleKind('relay_router')}
        >
          <strong>Défonceuse sur relais</strong>
          <span>Marche/arrêt par sortie relais, régime manuel</span>
        </button>
        <button
          type="button"
          class="tile"
          class:selected={draft.capabilities.spindle.kind === 'manual_router'}
          onclick={() => setSpindleKind('manual_router')}
        >
          <strong>Broche manuelle</strong>
          <span>Démarrage / arrêt gérés par l’opérateur</span>
        </button>
      </div>

      <div class="field-grid">
        <label class="field">
          <span>Régime min (tr/min)</span>
          <input class="input tabular" type="number" step="500" bind:value={draft.capabilities.spindle.min_rpm.value} />
        </label>
        <label class="field">
          <span>Régime max (tr/min)</span>
          <input class="input tabular" type="number" step="500" bind:value={draft.capabilities.spindle.max_rpm.value} />
        </label>
      </div>

      <h3>Aspiration copeaux</h3>
      <div class="tile-grid">
        <button
          type="button"
          class="tile"
          class:selected={draft.workshop.dust_extraction.mode === 'manual'}
          onclick={() => setDustMode('manual')}
        >
          <strong>Manuelle (non câblée)</strong>
          <span>Bouton manuel dans FabSBP sans blocage prévol</span>
        </button>
        <button
          type="button"
          class="tile"
          class:selected={draft.workshop.dust_extraction.mode === 'output_relay'}
          onclick={() => setDustMode('output_relay')}
        >
          <strong>Relais sur sortie libre</strong>
          <span>Asservissement sur OUT5–OUT12 avec délai de mise en route</span>
        </button>
      </div>

      <div class="field-grid">
        <label class="field">
          <span>Sortie dédiée (OUT)</span>
          <select class="input" value={dustPinChoice} onchange={(e) => updateDustPin(Number(e.currentTarget.value))}>
            {#each [5, 6, 7, 8, 9, 10, 11, 12] as pin (pin)}
              <option value={pin}>OUT{pin}</option>
            {/each}
          </select>
        </label>
        <label class="field">
          <span>Délai montée aspiration (s)</span>
          <input class="input tabular" type="number" min="0" max="30" bind:value={draft.workshop.dust_extraction.spinup_delay_seconds} />
        </label>
      </div>
    </div>
  {:else}
    <div class="pane">
      <h3>Habitudes de préparation par défaut</h3>
      <div class="tile-grid">
        <button
          type="button"
          class="tile"
          class:selected={draft.workflow.default_z_surface === 'stock_top'}
          onclick={() => setDefaultZSurface('stock_top')}
        >
          <strong>Z0 = Dessus du brut</strong>
          <span>Platine posée sur la pièce (gravure, poches, épaisseur variable)</span>
        </button>
        <button
          type="button"
          class="tile"
          class:selected={draft.workflow.default_z_surface === 'spoilboard'}
          onclick={() => setDefaultZSurface('spoilboard')}
        >
          <strong>Z0 = Plateau / martyr</strong>
          <span>Découpe traversante sans entamer le martyr (ex. tr9.sbp)</span>
        </button>
      </div>

      <div class="tile-grid">
        <button
          type="button"
          class="tile"
          class:selected={draft.workflow.default_z_method === 'motorized_z_plate'}
          onclick={() => setDefaultZMethod('motorized_z_plate')}
        >
          <strong>Palpage platine Z</strong>
          <span>Exige une platine Z activée</span>
        </button>
        <button
          type="button"
          class="tile"
          class:selected={draft.workflow.default_z_method === 'manual_shim_or_paper'}
          onclick={() => setDefaultZMethod('manual_shim_or_paper')}
        >
          <strong>Effleurement papier / cale</strong>
          <span>Sans platine motorisée</span>
        </button>
      </div>

      <div class="diag-box">
        <TechnicalDiagram kind="z_reference" />
      </div>

      <div class="val-card" class:bad={!validation.is_valid} class:ok={validation.is_valid}>
        <div class="val-head">
          {#if validation.is_valid}
            <CheckCircle2 size={15} />
            <strong>Profil conforme au schéma FabSBP (révision 1 · Brouillon)</strong>
          {:else}
            <AlertTriangle size={15} />
            <strong>{validation.errors.length} incohérence(s) bloquante(s) à corriger</strong>
          {/if}
          <button type="button" class="btn sm ml" onclick={() => void refreshValidation()}>Revérifier</button>
        </div>

        {#if validation.errors.length > 0}
          <ul class="err-list">
            {#each validation.errors as err (err.code + err.field)}
              <li><code>{err.code}</code> — {err.message}</li>
            {/each}
          </ul>
        {/if}

        {#if validation.placeholder_fields.length > 0}
          <p class="ph-note">
            <strong>{validation.placeholder_fields.length} champ(s) provisoires (placeholder)</strong> conservés
            explicitement jusqu’à vérification atelier :
            <code>{validation.placeholder_fields.join(', ')}</code>.
          </p>
        {/if}

        {#if saveError}
          <p class="save-err" role="alert">{saveError}</p>
        {/if}
      </div>
    </div>
  {/if}

  {#snippet footer()}
    <button type="button" class="btn" onclick={onclose}>Annuler</button>
    <div class="spacer"></div>
    {#if step > 0}
      <button type="button" class="btn" onclick={() => (step -= 1)}>
        <ChevronLeft size={14} />Précédent
      </button>
    {/if}
    {#if step < STEPS.length - 1}
      <button type="button" class="btn primary" onclick={() => (step += 1)}>
        Suivant<ChevronRight size={14} />
      </button>
    {:else}
      <button
        type="button"
        class="btn primary"
        disabled={saving || !validation.is_valid}
        onclick={() => void submitProfile()}
      >
        <Sparkles size={14} />
        {saving ? 'Enregistrement…' : 'Créer et activer (.toml)'}
      </button>
    {/if}
  {/snippet}
</Dialog>

<style>
  .steps {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    padding-bottom: var(--s2);
    border-bottom: 1px solid var(--border);
  }

  .step-pill {
    padding: 4px 10px;
    border-radius: 999px;
    border: 1px solid var(--border);
    background: var(--bg-inset);
    color: var(--text-secondary);
    font-size: var(--fs-xs);
    font-weight: 600;
    cursor: pointer;
  }

  .step-pill.active {
    background: var(--accent);
    border-color: var(--accent);
    color: #fff;
  }

  .step-pill.done {
    background: var(--success-tint);
    border-color: var(--success-border);
    color: var(--success);
  }

  .pane {
    display: grid;
    gap: var(--s3);
  }

  .hint {
    margin: 0;
    font-size: var(--fs-sm);
    color: var(--text-secondary);
  }

  .field-grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: var(--s2);
  }

  .field-grid.cols3 {
    grid-template-columns: repeat(3, minmax(0, 1fr));
  }

  .field {
    display: grid;
    gap: 4px;
    font-size: var(--fs-xs);
    color: var(--text-secondary);
  }

  .tile-grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: var(--s2);
  }

  .tile-grid.cols3 {
    grid-template-columns: repeat(3, minmax(0, 1fr));
  }

  .tile {
    display: grid;
    gap: 4px;
    text-align: left;
    padding: var(--s2) var(--s3);
    border-radius: var(--radius);
    border: 1px solid var(--border-strong);
    background: var(--bg-panel);
    color: var(--text-primary);
    cursor: pointer;
    transition: border-color 120ms ease, background-color 120ms ease;
  }

  .tile strong {
    font-size: var(--fs-sm);
  }

  .tile span {
    font-size: var(--fs-xs);
    color: var(--text-secondary);
    line-height: 1.35;
  }

  .tile:hover {
    background: var(--bg-hover);
  }

  .tile.selected {
    border-color: var(--accent);
    background: var(--accent-tint);
  }

  .diag-box {
    border: 1px solid var(--border);
    border-radius: var(--radius);
    background: var(--bg-inset);
    padding: var(--s2);
  }

  .val-card {
    display: grid;
    gap: var(--s2);
    padding: var(--s3);
    border-radius: var(--radius);
    border: 1px solid var(--border);
  }

  .val-card.ok {
    background: var(--success-tint);
    border-color: var(--success-border);
  }

  .val-card.bad {
    background: var(--danger-tint);
    border-color: var(--danger-border);
  }

  .val-head {
    display: flex;
    align-items: center;
    gap: var(--s2);
    font-size: var(--fs-sm);
  }

  .ml {
    margin-left: auto;
  }

  .err-list {
    margin: 0;
    padding-left: 18px;
    font-size: var(--fs-xs);
    color: var(--danger-text);
  }

  .ph-note {
    margin: 0;
    font-size: var(--fs-xs);
    color: var(--text-secondary);
    line-height: 1.45;
  }

  .save-err {
    margin: 0;
    font-size: var(--fs-xs);
    font-weight: 600;
    color: var(--danger-text);
  }

  .spacer {
    flex: 1;
  }
</style>
