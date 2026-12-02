<script lang="ts">
  // Sélecteur, inspecteur quotidien de `MachineProfile` TOML et gestionnaire
  // de surcharges ponctuelles de tâche (`JobSetupOverride`) — `M9.3` (`R-025`).
  import { onMount } from 'svelte';
  import {
    AlertTriangle,
    ArrowDown,
    ArrowUp,
    CheckCircle2,
    FileCode2,
    Plus,
    RotateCcw,
    Save,
    ShieldCheck,
    SlidersHorizontal,
    Trash2,
  } from '@lucide/svelte';
  import ProfileWizardModal from './ProfileWizardModal.svelte';
  import { daemon } from '../lib/daemonClient.svelte';
  import { mock } from '../lib/mockMachine.svelte';
  import { ui } from '../lib/ui.svelte';
  import {
    WORKFLOW_ACTION_CATALOG,
    createStarterProfile,
    describeWorkflowActionShort,
    lifecycleLabelFr,
    validateProfileOfflineFallback,
    type DustMode,
    type JobSetupOverrideDto,
    type MachineProfileDto,
    type MeasuredValueDto,
    type PostProbeRetract,
    type ProfileDocumentDto,
    type ProfileSummaryDto,
    type ProfileValidationDto,
    type SpindleKind,
    type WorkflowSequenceKind,
    type ZMethod,
    type ZSurface,
  } from '../lib/profileTypes';

  let profiles = $state<ProfileSummaryDto[]>([]);
  let currentPath = $state('profiles/shopbot-prs-atelier.toml');
  let edited = $state<MachineProfileDto>(createStarterProfile('shopbot-prs-atelier', 'ShopBot PRS — Atelier (600 × 1200 mm)'));
  let validation = $state<ProfileValidationDto>({ is_valid: true, errors: [], placeholder_fields: [] });
  let tomlPreview = $state('');
  let showToml = $state(false);
  let showWizard = $state(false);
  let dirty = $state(false);
  let saving = $state(false);
  let statusBanner = $state<{ kind: 'ok' | 'err'; text: string } | null>(null);

  // État local de la surcharge ponctuelle de tâche (`JobSetupOverride`) — ne touche jamais le TOML.
  let ovZSurface = $state<'' | ZSurface>(mock.activeJobOverride?.required_z_surface ?? '');
  let ovZMethod = $state<'' | ZMethod>(mock.activeJobOverride?.required_z_method ?? '');
  let ovDust = $state<'' | 'yes' | 'no'>(
    mock.activeJobOverride?.require_dust_extraction_ready === true
      ? 'yes'
      : mock.activeJobOverride?.require_dust_extraction_ready === false
        ? 'no'
        : '',
  );

  // Garde la surcharge synchronisée si elle change côté démon.
  $effect(() => {
    const ov = mock.activeJobOverride;
    ovZSurface = ov?.required_z_surface ?? '';
    ovZMethod = ov?.required_z_method ?? '';
    ovDust =
      ov?.require_dust_extraction_ready === true
        ? 'yes'
        : ov?.require_dust_extraction_ready === false
          ? 'no'
          : '';
  });

  function applyDocument(doc: ProfileDocumentDto) {
    currentPath = doc.path;
    edited = structuredClone(doc.profile);
    validation = doc.validation;
    tomlPreview = doc.toml_preview;
    dirty = false;
    statusBanner = null;
  }

  async function loadFromDaemon() {
    if (!daemon.isTauri) {
      const starter = createStarterProfile('shopbot-prs-atelier', 'ShopBot PRS — Atelier (600 × 1200 mm)');
      starter.revision = 3;
      const val = validateProfileOfflineFallback(starter);
      edited = starter;
      validation = val;
      profiles = [
        {
          id: starter.id,
          name: starter.name,
          revision: starter.revision,
          path: 'profiles/shopbot-prs-atelier.toml',
          lifecycle_stage: starter.lifecycle.stage,
          is_valid: val.is_valid,
          placeholder_count: val.placeholder_fields.length,
          is_active: true,
        },
      ];
      tomlPreview = `# Aperçu navigateur hors démon\nid = "${starter.id}"\nrevision = ${starter.revision}`;
      return;
    }

    try {
      const [list, doc] = await Promise.all([daemon.listProfiles(), daemon.getActiveProfile()]);
      profiles = list;
      applyDocument(doc);
    } catch (err) {
      statusBanner = { kind: 'err', text: err instanceof Error ? err.message : String(err) };
    }
  }

  onMount(() => {
    void loadFromDaemon();
  });

  async function selectProfile(path: string) {
    if (!daemon.isTauri) return;
    try {
      const doc = await daemon.selectProfile(path);
      profiles = await daemon.listProfiles();
      applyDocument(doc);
      ui.toast(`Profil « ${doc.profile.name} » activé (rév. ${doc.profile.revision}).`);
    } catch (err) {
      statusBanner = { kind: 'err', text: err instanceof Error ? err.message : String(err) };
    }
  }

  async function revalidateNow() {
    dirty = true;
    statusBanner = null;
    if (daemon.isTauri) {
      try {
        validation = await daemon.validateProfile(edited);
        return;
      } catch {
        // Repli local si démon indisponible.
      }
    }
    validation = validateProfileOfflineFallback(edited);
  }

  function toggleMeasuredStatus(mv: MeasuredValueDto<number>, defaultNote: string): MeasuredValueDto<number> {
    if (mv.status === 'confirmed') {
      return { status: 'placeholder', value: mv.value, note: defaultNote };
    }
    return { status: 'confirmed', value: mv.value };
  }

  function setLifecycleStage(stage: string) {
    if (stage === 'draft') {
      edited.lifecycle = { stage: 'draft' };
    } else if (stage === 'configured') {
      edited.lifecycle = { stage: 'configured' };
    } else if (stage === 'software_validated') {
      edited.lifecycle = { stage: 'software_validated' };
    } else if (stage === 'physically_validated') {
      edited.lifecycle = { stage: 'physically_validated', protocol_ref: '', validated_on: '' };
    }
    void revalidateNow();
  }

  function toggleZPlate(enabled: boolean) {
    if (enabled) {
      edited.workshop.z_plate = edited.workshop.z_plate
        ? { ...edited.workshop.z_plate, enabled: true }
        : {
            enabled: true,
            thickness_mm: { status: 'confirmed', value: 3.2 },
            input_pin: { status: 'confirmed', value: 1 },
            approach_feed_mm_min: {
              status: 'placeholder',
              value: 300,
              note: 'Vitesse d’approche palpage Z à confirmer (M12.2)',
            },
          };
    } else {
      edited.workshop.z_plate = null;
    }
    void revalidateNow();
  }

  function setDustPin(pin: number) {
    edited.workshop.dust_extraction.output_pin = { status: 'confirmed', value: pin };
    mock.dustOutputPin = pin;
    void revalidateNow();
  }

  async function saveChanges() {
    saving = true;
    statusBanner = null;
    try {
      if (daemon.isTauri) {
        const res = await daemon.saveProfile(edited, false, true);
        if (!res.ok) {
          validation = res.validation;
          statusBanner = { kind: 'err', text: res.message };
          return;
        }
        profiles = res.list;
        applyDocument(res.document);
        statusBanner = {
          kind: 'ok',
          text: `Profil enregistré dans ${res.document.path} (révision ${res.document.profile.revision}).`,
        };
        ui.toast(`Profil enregistré (rév. ${res.document.profile.revision}).`);
        return;
      }

      const val = validateProfileOfflineFallback(edited);
      validation = val;
      if (!val.is_valid) {
        statusBanner = {
          kind: 'err',
          text: `Profil refusé : ${val.errors.map((e) => `[${e.code}] ${e.message}`).join(' ; ')}`,
        };
        return;
      }
      edited.revision += 1;
      dirty = false;
      statusBanner = { kind: 'ok', text: `Profil mis à jour en mémoire (révision ${edited.revision}).` };
    } catch (err) {
      statusBanner = { kind: 'err', text: err instanceof Error ? err.message : String(err) };
    } finally {
      saving = false;
    }
  }

  async function applyJobOverride() {
    const next: JobSetupOverrideDto = {};
    if (ovZSurface) next.required_z_surface = ovZSurface;
    if (ovZMethod) next.required_z_method = ovZMethod;
    if (ovDust === 'yes') next.require_dust_extraction_ready = true;
    if (ovDust === 'no') next.require_dust_extraction_ready = false;
    await mock.setJobOverride(next);
  }

  async function clearJobOverride() {
    ovZSurface = '';
    ovZMethod = '';
    ovDust = '';
    await mock.setJobOverride(null);
  }

  const hasOverride = $derived(mock.activeJobOverride !== null);
  const dustPins = [5, 6, 7, 8, 9, 10, 11, 12];

  // Éditeur visuel des séquences structurées M9A (zéro script OpenSBP arbitraire).
  let routineTab = $state<WorkflowSequenceKind>('pre_job');
  let addActionId = $state('start_dust_extraction');

  function getRoutineList(seq: WorkflowSequenceKind) {
    if (seq === 'pre_job') return edited.workflow.pre_job_actions;
    if (seq === 'tool_change') return edited.workflow.tool_change_actions;
    return edited.workflow.post_job_actions;
  }

  function setRoutineList(seq: WorkflowSequenceKind, next: MachineProfileDto['workflow']['pre_job_actions']) {
    if (seq === 'pre_job') edited.workflow.pre_job_actions = next;
    else if (seq === 'tool_change') edited.workflow.tool_change_actions = next;
    else edited.workflow.post_job_actions = next;
    void revalidateNow();
  }

  function moveRoutineStep(seq: WorkflowSequenceKind, idx: number, dir: -1 | 1) {
    const list = [...getRoutineList(seq)];
    const target = idx + dir;
    if (target < 0 || target >= list.length) return;
    const [item] = list.splice(idx, 1);
    list.splice(target, 0, item);
    setRoutineList(seq, list);
  }

  function removeRoutineStep(seq: WorkflowSequenceKind, idx: number) {
    const list = [...getRoutineList(seq)];
    list.splice(idx, 1);
    setRoutineList(seq, list);
  }

  function addRoutineStep(seq: WorkflowSequenceKind) {
    const item = WORKFLOW_ACTION_CATALOG.find((c) => c.id === addActionId);
    if (!item) return;
    setRoutineList(seq, [...getRoutineList(seq), item.build()]);
  }

  function updatePositionField(kind: 'park' | 'tool_change', axis: 'x' | 'y' | 'z', val: number) {
    const cur =
      kind === 'park'
        ? (edited.workshop.park_position_mm ?? { x: 300, y: 1100, z: 120 })
        : (edited.workshop.tool_change_position_mm ?? { x: 300, y: 80, z: 120 });
    const next = { ...cur, [axis]: val };
    if (kind === 'park') edited.workshop.park_position_mm = next;
    else edited.workshop.tool_change_position_mm = next;
    void revalidateNow();
  }
</script>

<div class="pm-stage">
  {#if !mock.expertMode}
    <div class="pm-shell">
      <div class="pm-head">
        <div class="pm-title">
          <SlidersHorizontal size={17} />
          <div>
            <h2>Profil machine réservé au mode Expert</h2>
            <p class="sub">Passe en mode Expert dans la barre supérieure pour consulter ou modifier le profil.</p>
          </div>
        </div>
        <button class="btn primary" type="button" onclick={() => mock.selectScenario(mock.loadedJob ? 'setup' : 'empty')}>
          Retour au poste
        </button>
      </div>
    </div>
  {:else}
  <div class="pm-shell">
    <!-- En-tête + sélecteur de profils -->
    <div class="pm-head">
      <div class="pm-title">
        <SlidersHorizontal size={17} />
        <div>
          <h2>Inspecteur de profil machine</h2>
          <p class="sub">
            Fichier actif : <code class="mono">{currentPath}</code> ·
            <strong>rév. {edited.revision}</strong> ·
            <span class="stage-pill" class:valid={validation.is_valid && validation.placeholder_fields.length === 0}>
              {lifecycleLabelFr(edited.lifecycle.stage)}
            </span>
          </p>
        </div>
      </div>

      <div class="pm-actions">
        <button class="btn" type="button" onclick={() => (showWizard = true)}>
          <Plus size={14} />Nouvel assistant
        </button>
        <button
          class="btn primary"
          type="button"
          disabled={saving || !validation.is_valid}
          onclick={() => void saveChanges()}
        >
          <Save size={14} />{saving ? 'Enregistrement…' : dirty ? 'Enregistrer (rév. +1)' : 'Enregistrer'}
        </button>
        <button class="btn" type="button" onclick={() => mock.selectScenario(mock.loadedJob ? 'setup' : 'empty')}>
          Retour au poste
        </button>
      </div>
    </div>

    <!-- Barre des profils découverts dans profiles/ -->
    {#if profiles.length > 0}
      <div class="profile-strip" role="list" aria-label="Profils disponibles">
        {#each profiles as prof (prof.path)}
          <button
            type="button"
            class="prof-chip"
            class:active={prof.id === edited.id}
            onclick={() => void selectProfile(prof.path)}
          >
            <span class="pname">{prof.name}</span>
            <span class="pmeta tabular">
              rév. {prof.revision} · {lifecycleLabelFr(prof.lifecycle_stage)} ·
              {prof.placeholder_count} prov.
            </span>
          </button>
        {/each}
      </div>
    {/if}

    <!-- Retour d'enregistrement ou d'erreur -->
    {#if statusBanner}
      <div class="banner" class:ok={statusBanner.kind === 'ok'} class:bad={statusBanner.kind === 'err'} role="status">
        {#if statusBanner.kind === 'ok'}
          <CheckCircle2 size={15} />
        {:else}
          <AlertTriangle size={15} />
        {/if}
        <span>{statusBanner.text}</span>
      </div>
    {/if}

    <!-- Erreurs bloquantes de validation (`fabsbp-profile`) -->
    {#if validation.errors.length > 0}
      <div class="banner bad" role="alert">
        <AlertTriangle size={16} />
        <div>
          <strong>Enregistrement bloqué — {validation.errors.length} erreur(s) de cohérence :</strong>
          <ul class="err-list">
            {#each validation.errors as err (err.code + err.field)}
              <li><code>{err.code}</code> ({err.field}) : {err.message}</li>
            {/each}
          </ul>
        </div>
      </div>
    {/if}

    <!-- Grille 2 colonnes : paramètres du profil (TOML) -->
    <div class="grid2">
      <!-- Carte 1 : Enveloppe & cycle de vie -->
      <section class="box">
        <h3>Identité, cycle de vie & plateau</h3>
        <div class="rows">
          <label class="row-field">
            <span>Nom du profil</span>
            <input class="input" type="text" bind:value={edited.name} oninput={() => void revalidateNow()} />
          </label>

          <label class="row-field">
            <span>Statut de validation</span>
            <select class="input" value={edited.lifecycle.stage} onchange={(e) => setLifecycleStage(e.currentTarget.value)}>
              <option value="draft">Brouillon (Draft)</option>
              <option value="configured">Configuré (Configured)</option>
              <option value="software_validated">Validé logiciel (exige 0 provisoire)</option>
              <option value="physically_validated">Validé physique (exige preuve atelier + 0 provisoire)</option>
            </select>
          </label>

          {#if edited.lifecycle.stage === 'physically_validated'}
            <div class="phys-note">
              <ShieldCheck size={14} />
              <span>Aucune promotion physique n’est automatique : référence protocole supervisé et date obligatoires.</span>
            </div>
            <div class="sub2">
              <label class="row-field">
                <span>Réf. protocole</span>
                <input
                  class="input mono"
                  type="text"
                  bind:value={edited.lifecycle.protocol_ref}
                  oninput={() => void revalidateNow()}
                  placeholder="M11-2026-12-xx"
                />
              </label>
              <label class="row-field">
                <span>Date validation</span>
                <input
                  class="input mono"
                  type="text"
                  bind:value={edited.lifecycle.validated_on}
                  oninput={() => void revalidateNow()}
                  placeholder="2026-12-02"
                />
              </label>
            </div>
          {/if}

          <div class="mv-row">
            <span>Course X max (mm)</span>
            <input
              class="input sm-num tabular"
              type="number"
              step="1"
              bind:value={edited.capabilities.envelope_mm.x_max_mm.value}
              oninput={() => void revalidateNow()}
            />
            <button
              type="button"
              class="mv-pill"
              class:conf={edited.capabilities.envelope_mm.x_max_mm.status === 'confirmed'}
              onclick={() => {
                edited.capabilities.envelope_mm.x_max_mm = toggleMeasuredStatus(
                  edited.capabilities.envelope_mm.x_max_mm,
                  'Course X à mesurer',
                );
                void revalidateNow();
              }}
            >
              {edited.capabilities.envelope_mm.x_max_mm.status === 'confirmed' ? 'Confirmé' : 'Provisoire'}
            </button>
          </div>

          <div class="mv-row">
            <span>Course Y max (mm)</span>
            <input
              class="input sm-num tabular"
              type="number"
              step="1"
              bind:value={edited.capabilities.envelope_mm.y_max_mm.value}
              oninput={() => void revalidateNow()}
            />
            <button
              type="button"
              class="mv-pill"
              class:conf={edited.capabilities.envelope_mm.y_max_mm.status === 'confirmed'}
              onclick={() => {
                edited.capabilities.envelope_mm.y_max_mm = toggleMeasuredStatus(
                  edited.capabilities.envelope_mm.y_max_mm,
                  'Course Y à mesurer',
                );
                void revalidateNow();
              }}
            >
              {edited.capabilities.envelope_mm.y_max_mm.status === 'confirmed' ? 'Confirmé' : 'Provisoire'}
            </button>
          </div>

          <div class="mv-row">
            <span>Course Z (mm)</span>
            <input
              class="input sm-num tabular"
              type="number"
              step="0.1"
              bind:value={edited.capabilities.envelope_mm.z_travel_mm.value}
              oninput={() => void revalidateNow()}
            />
            <button
              type="button"
              class="mv-pill"
              class:conf={edited.capabilities.envelope_mm.z_travel_mm.status === 'confirmed'}
              onclick={() => {
                edited.capabilities.envelope_mm.z_travel_mm = toggleMeasuredStatus(
                  edited.capabilities.envelope_mm.z_travel_mm,
                  'Course Z à mesurer',
                );
                void revalidateNow();
              }}
            >
              {edited.capabilities.envelope_mm.z_travel_mm.status === 'confirmed' ? 'Confirmé' : 'Provisoire'}
            </button>
          </div>
        </div>
      </section>

      <!-- Carte 2 : Capteurs & platine Z -->
      <section class="box">
        <h3>Fins de course & platine de palpage Z</h3>
        <div class="rows">
          <div class="chk-row">
            <label class="chk">
              <input type="checkbox" bind:checked={edited.workshop.homing.x_has_switch} onchange={() => void revalidateNow()} />
              <span>Capteur X (IN2)</span>
            </label>
            <label class="chk">
              <input type="checkbox" bind:checked={edited.workshop.homing.y_has_switch} onchange={() => void revalidateNow()} />
              <span>Capteur Y (IN3)</span>
            </label>
            <label class="chk">
              <input type="checkbox" bind:checked={edited.workshop.homing.z_has_switch} onchange={() => void revalidateNow()} />
              <span>Capteur Z haut</span>
            </label>
          </div>

          <label class="chk">
            <input type="checkbox" bind:checked={edited.workflow.require_xy_homing} onchange={() => void revalidateNow()} />
            <span>Exiger le référencement XY avant tout usinage</span>
          </label>

          <label class="chk">
            <input
              type="checkbox"
              checked={Boolean(edited.workshop.z_plate?.enabled)}
              onchange={(e) => toggleZPlate(e.currentTarget.checked)}
            />
            <span>Platine de palpage Z active</span>
          </label>

          {#if edited.workshop.z_plate?.enabled}
            <div class="mv-row">
              <span>Épaisseur platine (mm)</span>
              <input
                class="input sm-num tabular"
                type="number"
                step="0.05"
                bind:value={edited.workshop.z_plate.thickness_mm.value}
                oninput={() => void revalidateNow()}
              />
              <button
                type="button"
                class="mv-pill"
                class:conf={edited.workshop.z_plate.thickness_mm.status === 'confirmed'}
                onclick={() => {
                  if (!edited.workshop.z_plate) return;
                  edited.workshop.z_plate.thickness_mm = toggleMeasuredStatus(
                    edited.workshop.z_plate.thickness_mm,
                    'Mesure au pied à coulisse à confirmer',
                  );
                  void revalidateNow();
                }}
              >
                {edited.workshop.z_plate.thickness_mm.status === 'confirmed' ? 'Confirmé' : 'Provisoire'}
              </button>
            </div>

            <div class="mv-row">
              <span>Approche Z (mm/min)</span>
              <input
                class="input sm-num tabular"
                type="number"
                step="10"
                bind:value={edited.workshop.z_plate.approach_feed_mm_min.value}
                oninput={() => void revalidateNow()}
              />
              <button
                type="button"
                class="mv-pill"
                class:conf={edited.workshop.z_plate.approach_feed_mm_min.status === 'confirmed'}
                onclick={() => {
                  if (!edited.workshop.z_plate) return;
                  edited.workshop.z_plate.approach_feed_mm_min = toggleMeasuredStatus(
                    edited.workshop.z_plate.approach_feed_mm_min,
                    'Vitesse d’approche prudente à valider (M12.2)',
                  );
                  void revalidateNow();
                }}
              >
                {edited.workshop.z_plate.approach_feed_mm_min.status === 'confirmed' ? 'Confirmé' : 'Provisoire'}
              </button>
            </div>
          {/if}
        </div>
      </section>

      <!-- Carte 3 : Broche & plafonds d'avance -->
      <section class="box">
        <h3>Broche & plafonds d’avance</h3>
        <div class="rows">
          <label class="row-field">
            <span>Type de broche</span>
            <select
              class="input"
              value={edited.capabilities.spindle.kind}
              onchange={(e) => {
                edited.capabilities.spindle.kind = e.currentTarget.value as SpindleKind;
                void revalidateNow();
              }}
            >
              <option value="vfd">Broche VFD (HSD COM7 + OUT1)</option>
              <option value="relay_router">Défonceuse sur relais</option>
              <option value="manual_router">Broche manuelle</option>
            </select>
          </label>

          <div class="mv-row">
            <span>Régime min (tr/min)</span>
            <input
              class="input sm-num tabular"
              type="number"
              step="500"
              bind:value={edited.capabilities.spindle.min_rpm.value}
              oninput={() => void revalidateNow()}
            />
            <button
              type="button"
              class="mv-pill"
              class:conf={edited.capabilities.spindle.min_rpm.status === 'confirmed'}
              onclick={() => {
                edited.capabilities.spindle.min_rpm = toggleMeasuredStatus(
                  edited.capabilities.spindle.min_rpm,
                  'Régime minimal sûr variateur HSD à vérifier',
                );
                void revalidateNow();
              }}
            >
              {edited.capabilities.spindle.min_rpm.status === 'confirmed' ? 'Confirmé' : 'Provisoire'}
            </button>
          </div>

          <div class="mv-row">
            <span>Régime max (tr/min)</span>
            <input
              class="input sm-num tabular"
              type="number"
              step="500"
              bind:value={edited.capabilities.spindle.max_rpm.value}
              oninput={() => void revalidateNow()}
            />
            <button
              type="button"
              class="mv-pill"
              class:conf={edited.capabilities.spindle.max_rpm.status === 'confirmed'}
              onclick={() => {
                edited.capabilities.spindle.max_rpm = toggleMeasuredStatus(
                  edited.capabilities.spindle.max_rpm,
                  'Régime max broche à confirmer',
                );
                void revalidateNow();
              }}
            >
              {edited.capabilities.spindle.max_rpm.status === 'confirmed' ? 'Confirmé' : 'Provisoire'}
            </button>
          </div>

          <div class="mv-row">
            <span>Plafond coupe XY (mm/min)</span>
            <input
              class="input sm-num tabular"
              type="number"
              step="100"
              bind:value={edited.capabilities.motion_limits.max_cut_feed_xy.value}
              oninput={() => void revalidateNow()}
            />
            <button
              type="button"
              class="mv-pill"
              class:conf={edited.capabilities.motion_limits.max_cut_feed_xy.status === 'confirmed'}
              onclick={() => {
                edited.capabilities.motion_limits.max_cut_feed_xy = toggleMeasuredStatus(
                  edited.capabilities.motion_limits.max_cut_feed_xy,
                  'Plafond coupe XY atelier à confirmer',
                );
                void revalidateNow();
              }}
            >
              {edited.capabilities.motion_limits.max_cut_feed_xy.status === 'confirmed' ? 'Confirmé' : 'Provisoire'}
            </button>
          </div>

          <div class="mv-row">
            <span>Plafond plongée Z (mm/min)</span>
            <input
              class="input sm-num tabular"
              type="number"
              step="50"
              bind:value={edited.capabilities.motion_limits.max_cut_feed_z.value}
              oninput={() => void revalidateNow()}
            />
            <button
              type="button"
              class="mv-pill"
              class:conf={edited.capabilities.motion_limits.max_cut_feed_z.status === 'confirmed'}
              onclick={() => {
                edited.capabilities.motion_limits.max_cut_feed_z = toggleMeasuredStatus(
                  edited.capabilities.motion_limits.max_cut_feed_z,
                  'Plafond plongée Z atelier à confirmer',
                );
                void revalidateNow();
              }}
            >
              {edited.capabilities.motion_limits.max_cut_feed_z.status === 'confirmed' ? 'Confirmé' : 'Provisoire'}
            </button>
          </div>
        </div>
      </section>

      <!-- Carte 4 : Aspiration & politique par défaut -->
      <section class="box">
        <h3>Aspiration & défauts d’atelier</h3>
        <div class="rows">
          <label class="chk">
            <input
              type="checkbox"
              bind:checked={edited.workshop.dust_extraction.wired}
              onchange={() => {
                edited.workshop.dust_extraction.mode = edited.workshop.dust_extraction.wired ? 'output_relay' : 'manual';
                void revalidateNow();
              }}
            />
            <span>Aspiration câblée / asservie sur le contrôleur</span>
          </label>

          <div class="sub2">
            <label class="row-field">
              <span>Sortie aspiration (OUT)</span>
              <select
                class="input"
                value={edited.workshop.dust_extraction.output_pin?.value ?? 5}
                onchange={(e) => setDustPin(Number(e.currentTarget.value))}
              >
                {#each dustPins as pin (pin)}
                  <option value={pin}>OUT{pin}</option>
                {/each}
              </select>
            </label>
            <label class="row-field">
              <span>Mode aspiration</span>
              <select
                class="input"
                value={edited.workshop.dust_extraction.mode}
                onchange={(e) => {
                  edited.workshop.dust_extraction.mode = e.currentTarget.value as DustMode;
                  edited.workshop.dust_extraction.wired = edited.workshop.dust_extraction.mode !== 'manual';
                  void revalidateNow();
                }}
              >
                <option value="manual">Manuel</option>
                <option value="output_relay">Relais sortie</option>
                <option value="input_feedback">Retour entrée</option>
                <option value="relay_with_feedback">Relais + retour</option>
              </select>
            </label>
          </div>

          <div class="sub2">
            <label class="row-field">
              <span>Surface Z0 par défaut</span>
              <select
                class="input"
                value={edited.workflow.default_z_surface}
                onchange={(e) => {
                  edited.workflow.default_z_surface = e.currentTarget.value as ZSurface;
                  void revalidateNow();
                }}
              >
                <option value="stock_top">Dessus du brut</option>
                <option value="spoilboard">Plateau / martyr</option>
              </select>
            </label>
            <label class="row-field">
              <span>Méthode Z0 par défaut</span>
              <select
                class="input"
                value={edited.workflow.default_z_method}
                onchange={(e) => {
                  edited.workflow.default_z_method = e.currentTarget.value as ZMethod;
                  void revalidateNow();
                }}
              >
                <option value="motorized_z_plate">Platine Z motorisée</option>
                <option value="manual_shim_or_paper">Cale ou papier (manuel)</option>
              </select>
            </label>
          </div>
        </div>
      </section>
    </div>

    <!-- Éditeur visuel des routines structurées M9A (avant tâche · changement d'outil · fin de tâche) -->
    <section class="box">
      <div class="ov-head">
        <div>
          <h3>Routines atelier & dégagements (palpage Z · changement d’outil · parcage)</h3>
          <p class="sub">
            Actions structurées typées uniquement (jamais de script OpenSBP arbitraire), avec niveau d’autorité
            requis affiché sur chaque étape.
          </p>
        </div>
        <label class="row-field retract-sel">
          <span>Remontée après palpage Z</span>
          <select
            class="input"
            value={edited.workflow.post_probe_retract}
            onchange={(e) => {
              edited.workflow.post_probe_retract = e.currentTarget.value as PostProbeRetract;
              void revalidateNow();
            }}
          >
            <option value="safe_z">Hauteur SafeZ</option>
            <option value="top_limit_switch">Fin de course Z haut (exige capteur Z)</option>
          </select>
        </label>
      </div>

      <div class="grid2">
        <div class="pos-card">
          <strong>Position changement d’outil (mm)</strong>
          <div class="pos-inputs">
            <label>X <input class="input sm-num tabular" type="number" step="10" value={edited.workshop.tool_change_position_mm?.x ?? 300} oninput={(e) => updatePositionField('tool_change', 'x', Number(e.currentTarget.value))} /></label>
            <label>Y <input class="input sm-num tabular" type="number" step="10" value={edited.workshop.tool_change_position_mm?.y ?? 80} oninput={(e) => updatePositionField('tool_change', 'y', Number(e.currentTarget.value))} /></label>
            <label>Z <input class="input sm-num tabular" type="number" step="5" value={edited.workshop.tool_change_position_mm?.z ?? 120} oninput={(e) => updatePositionField('tool_change', 'z', Number(e.currentTarget.value))} /></label>
          </div>
        </div>
        <div class="pos-card">
          <strong>Position parcage fin de tâche (mm)</strong>
          <div class="pos-inputs">
            <label>X <input class="input sm-num tabular" type="number" step="10" value={edited.workshop.park_position_mm?.x ?? 300} oninput={(e) => updatePositionField('park', 'x', Number(e.currentTarget.value))} /></label>
            <label>Y <input class="input sm-num tabular" type="number" step="10" value={edited.workshop.park_position_mm?.y ?? 1100} oninput={(e) => updatePositionField('park', 'y', Number(e.currentTarget.value))} /></label>
            <label>Z <input class="input sm-num tabular" type="number" step="5" value={edited.workshop.park_position_mm?.z ?? 120} oninput={(e) => updatePositionField('park', 'z', Number(e.currentTarget.value))} /></label>
          </div>
        </div>
      </div>

      <div class="rt-tabs" role="tablist" aria-label="Séquence à éditer">
        <button type="button" role="tab" aria-selected={routineTab === 'pre_job'} class="rt-tab" class:on={routineTab === 'pre_job'} onclick={() => (routineTab = 'pre_job')}>
          Avant tâche ({edited.workflow.pre_job_actions.length})
        </button>
        <button type="button" role="tab" aria-selected={routineTab === 'tool_change'} class="rt-tab" class:on={routineTab === 'tool_change'} onclick={() => (routineTab = 'tool_change')}>
          Changement d’outil ({edited.workflow.tool_change_actions.length})
        </button>
        <button type="button" role="tab" aria-selected={routineTab === 'post_job'} class="rt-tab" class:on={routineTab === 'post_job'} onclick={() => (routineTab = 'post_job')}>
          Fin de tâche ({edited.workflow.post_job_actions.length})
        </button>
      </div>

      <ol class="rt-list">
        {#each getRoutineList(routineTab) as act, idx (routineTab + '-' + idx)}
          {@const meta = describeWorkflowActionShort(act)}
          <li class="rt-row">
            <span class="rt-num tabular">{idx + 1}.</span>
            <span class="rt-lbl">{meta.label}</span>
            <span class="rt-auth">{meta.authorityBadge}</span>
            <div class="rt-btns">
              <button type="button" class="btn sm quiet" aria-label="Monter" disabled={idx === 0} onclick={() => moveRoutineStep(routineTab, idx, -1)}>
                <ArrowUp size={12} />
              </button>
              <button type="button" class="btn sm quiet" aria-label="Descendre" disabled={idx === getRoutineList(routineTab).length - 1} onclick={() => moveRoutineStep(routineTab, idx, 1)}>
                <ArrowDown size={12} />
              </button>
              <button type="button" class="btn sm quiet" aria-label="Supprimer" onclick={() => removeRoutineStep(routineTab, idx)}>
                <Trash2 size={12} />
              </button>
            </div>
          </li>
        {/each}
      </ol>

      <div class="rt-add">
        <select class="input" bind:value={addActionId}>
          {#each WORKFLOW_ACTION_CATALOG as item (item.id)}
            <option value={item.id}>[{item.authorityBadge}] {item.label}</option>
          {/each}
        </select>
        <button type="button" class="btn sm" onclick={() => addRoutineStep(routineTab)}>
          <Plus size={12} />Ajouter étape
        </button>
      </div>
    </section>

    <!-- Encadré distinct : Réglages temporaires pour le fichier en cours -->
    <section class="box override-box">
      <div class="ov-head">
        <div>
          <h3>Réglages temporaires (pour ce fichier uniquement)</h3>
          <p class="sub">
            Modifie uniquement les vérifications pour la découpe en cours — <strong>ne modifie jamais</strong> ton
            profil machine <code>{currentPath}</code>.
          </p>
        </div>
        {#if hasOverride}
          <button class="btn sm" type="button" onclick={() => void clearJobOverride()}>
            <RotateCcw size={12} />Revenir aux réglages du profil
          </button>
        {/if}
      </div>

      <div class="ov-grid">
        <label class="row-field">
          <span>Surface Z0 requise (ce fichier)</span>
          <select class="input" bind:value={ovZSurface} onchange={() => void applyJobOverride()}>
            <option value="">Défaut profil ({edited.workflow.default_z_surface === 'spoilboard' ? 'Plateau / martyr' : 'Dessus du brut'})</option>
            <option value="spoilboard">Temporaire : Plateau / martyr</option>
            <option value="stock_top">Temporaire : Dessus du brut</option>
          </select>
        </label>

        <label class="row-field">
          <span>Méthode Z0 requise (ce fichier)</span>
          <select class="input" bind:value={ovZMethod} onchange={() => void applyJobOverride()}>
            <option value="">Défaut profil ({edited.workflow.default_z_method === 'motorized_z_plate' ? 'Platine Z' : 'Manuel'})</option>
            <option value="motorized_z_plate">Temporaire : Platine Z motorisée</option>
            <option value="manual_shim_or_paper">Temporaire : Cale ou papier (manuel)</option>
          </select>
        </label>

        <label class="row-field">
          <span>Aspiration requise (ce fichier)</span>
          <select class="input" bind:value={ovDust} onchange={() => void applyJobOverride()}>
            <option value="">Défaut profil ({edited.workshop.dust_extraction.wired ? 'Exigée' : 'Non exigée'})</option>
            <option value="yes">Temporaire : Aspiration exigée</option>
            <option value="no">Temporaire : Non exigée</option>
          </select>
        </label>
      </div>
    </section>

    <!-- Champs provisoires (placeholder) restants -->
    <section class="box" class:warn-box={validation.placeholder_fields.length > 0}>
      <div class="ov-head">
        <h3>
          {#if validation.placeholder_fields.length > 0}
            Champs encore provisoires (placeholder : {validation.placeholder_fields.length})
          {:else}
            Tous les paramètres physiques sont confirmés (0 placeholder)
          {/if}
        </h3>
        <button class="btn sm" type="button" onclick={() => (showToml = !showToml)}>
          <FileCode2 size={12} />{showToml ? 'Masquer TOML' : 'Voir TOML'}
        </button>
      </div>

      {#if validation.placeholder_fields.length > 0}
        <ul class="ph-list">
          {#each validation.placeholder_fields as field (field)}
            <li><code>{field}</code> — en attente de confirmation physique atelier</li>
          {/each}
        </ul>
      {:else}
        <p class="sub">Le profil peut désormais être promu en <em>Validé logiciel</em> (ou <em>Validé physique</em> après protocole supervisé).</p>
      {/if}

      {#if showToml}
        <pre class="toml-pre">{tomlPreview}</pre>
      {/if}
    </section>
  </div>
  {/if}
</div>

{#if showWizard}
  <ProfileWizardModal
    onclose={() => (showWizard = false)}
    oncreated={(doc, list) => {
      profiles = list;
      applyDocument(doc);
      ui.toast(`Nouveau profil « ${doc.profile.name} » créé et activé.`);
    }}
  />
{/if}

<style>
  .pm-stage {
    height: 100%;
    overflow: auto;
    padding: var(--s2);
  }

  .pm-shell {
    display: grid;
    gap: var(--s3);
    max-width: 960px;
    margin: 0 auto;
    padding: var(--s3);
    background: var(--bg-panel);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
  }

  .pm-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--s2);
    flex-wrap: wrap;
  }

  .pm-title {
    display: flex;
    align-items: center;
    gap: var(--s2);
  }

  .pm-title h2 {
    margin: 0;
    font-size: 15px;
  }

  .pm-actions {
    display: flex;
    align-items: center;
    gap: 6px;
    flex-wrap: wrap;
  }

  .sub {
    margin: 2px 0 0;
    font-size: var(--fs-xs);
    color: var(--text-secondary);
  }

  .stage-pill {
    display: inline-block;
    padding: 1px 6px;
    border-radius: 999px;
    background: var(--warning-tint);
    border: 1px solid var(--warning-border);
    color: var(--warning);
    font-weight: 600;
  }

  .stage-pill.valid {
    background: var(--success-tint);
    border-color: var(--success-border);
    color: var(--success);
  }

  .profile-strip {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }

  .prof-chip {
    display: grid;
    gap: 2px;
    text-align: left;
    padding: 6px 10px;
    border-radius: var(--radius);
    border: 1px solid var(--border-strong);
    background: var(--bg-inset);
    color: var(--text-primary);
    cursor: pointer;
  }

  .prof-chip.active {
    border-color: var(--accent);
    background: var(--accent-tint);
  }

  .pname {
    font-size: var(--fs-xs);
    font-weight: 600;
  }

  .pmeta {
    font-size: 10.5px;
    color: var(--text-secondary);
  }

  .banner {
    display: flex;
    align-items: flex-start;
    gap: var(--s2);
    padding: var(--s2) var(--s3);
    border-radius: var(--radius);
    border: 1px solid var(--border);
    font-size: var(--fs-xs);
  }

  .banner.ok {
    background: var(--success-tint);
    border-color: var(--success-border);
    color: var(--success);
  }

  .banner.bad {
    background: var(--danger-tint);
    border-color: var(--danger-border);
    color: var(--danger-text);
  }

  .err-list {
    margin: 4px 0 0;
    padding-left: 16px;
  }

  .grid2 {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: var(--s2);
  }

  @media (max-width: 820px) {
    .grid2,
    .ov-grid {
      grid-template-columns: 1fr;
    }
  }

  .box {
    display: grid;
    gap: var(--s2);
    padding: var(--s3);
    background: var(--bg-inset);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    align-content: start;
  }

  .box h3 {
    margin: 0;
    font-size: var(--fs-xs);
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--text-section);
  }

  .rows {
    display: grid;
    gap: 8px;
  }

  .row-field {
    display: grid;
    gap: 3px;
    font-size: var(--fs-xs);
    color: var(--text-secondary);
  }

  .sub2 {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 8px;
  }

  .mv-row {
    display: grid;
    grid-template-columns: 1fr 84px 78px;
    align-items: center;
    gap: 6px;
    font-size: var(--fs-xs);
    color: var(--text-secondary);
  }

  .sm-num {
    height: 26px;
    padding: 0 6px;
    font-size: var(--fs-xs);
  }

  .mv-pill {
    height: 26px;
    border-radius: var(--radius);
    border: 1px solid var(--warning-border);
    background: var(--warning-tint);
    color: var(--warning);
    font-size: 10.5px;
    font-weight: 600;
    cursor: pointer;
  }

  .mv-pill.conf {
    border-color: var(--success-border);
    background: var(--success-tint);
    color: var(--success);
  }

  .chk-row {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
  }

  .chk {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: var(--fs-xs);
    color: var(--text-primary);
    cursor: pointer;
  }

  .phys-note {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 6px 8px;
    border-radius: var(--radius);
    background: var(--info-tint);
    color: var(--info);
    font-size: 11px;
  }

  .override-box {
    border-style: dashed;
    border-color: var(--accent);
    background: var(--bg-panel);
  }

  .ov-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--s2);
    flex-wrap: wrap;
  }

  .ov-grid {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: var(--s2);
  }

  .warn-box {
    border-color: var(--warning-border);
    background: var(--warning-tint);
  }

  .ph-list {
    margin: 0;
    padding-left: 18px;
    font-size: var(--fs-xs);
    color: var(--text-primary);
    display: grid;
    gap: 3px;
  }

  .toml-pre {
    margin: 0;
    padding: var(--s2);
    max-height: 220px;
    overflow: auto;
    border-radius: var(--radius);
    background: var(--bg-panel);
    border: 1px solid var(--border);
    font-family: var(--font-mono);
    font-size: 11px;
    line-height: 1.45;
  }

  .retract-sel {
    min-width: 240px;
  }

  .pos-card {
    display: grid;
    gap: 6px;
    padding: 8px 10px;
    border-radius: var(--radius);
    border: 1px solid var(--border);
    background: var(--bg-panel);
    font-size: var(--fs-xs);
  }

  .pos-inputs {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 6px;
  }

  .pos-inputs label {
    display: grid;
    grid-template-columns: 14px 1fr;
    align-items: center;
    gap: 4px;
    color: var(--text-secondary);
  }

  .rt-tabs {
    display: flex;
    gap: 4px;
    flex-wrap: wrap;
  }

  .rt-tab {
    padding: 4px 10px;
    border-radius: var(--radius);
    border: 1px solid var(--border-strong);
    background: var(--bg-panel);
    color: var(--text-secondary);
    font-size: var(--fs-xs);
    font-weight: 600;
    cursor: pointer;
  }

  .rt-tab.on {
    border-color: var(--accent);
    background: var(--accent-tint);
    color: var(--text-primary);
  }

  .rt-list {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    gap: 5px;
  }

  .rt-row {
    display: grid;
    grid-template-columns: 20px 1fr auto auto;
    align-items: center;
    gap: 8px;
    padding: 5px 8px;
    border-radius: var(--radius);
    border: 1px solid var(--border);
    background: var(--bg-panel);
    font-size: var(--fs-xs);
  }

  .rt-num {
    color: var(--text-muted);
  }

  .rt-lbl {
    color: var(--text-primary);
  }

  .rt-auth {
    padding: 1px 6px;
    border-radius: 999px;
    border: 1px solid var(--border-strong);
    background: var(--bg-inset);
    color: var(--text-secondary);
    font-size: 10px;
    font-weight: 700;
  }

  .rt-btns {
    display: inline-flex;
    gap: 2px;
  }

  .rt-add {
    display: grid;
    grid-template-columns: 1fr auto;
    gap: 8px;
    align-items: center;
  }
</style>
