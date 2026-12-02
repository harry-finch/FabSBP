<script lang="ts">
  // Bandeau compact de préparation guidée (`M9A` / `R-012`) affiché UNIQUEMENT
  // en mode « Guidé » au-dessus de la prévisualisation 2D/3D.
  // Affiche une étape restante à la fois ; chaque étape validée (depuis ce bandeau
  // ou depuis le panneau gauche) disparaît automatiquement. Cliquer sur le bandeau
  // déroule toutes les étapes restantes pour les réaliser dans n'importe quel ordre.
  import {
    AlertTriangle,
    BookOpen,
    CheckCircle2,
    ChevronDown,
    ChevronUp,
    CircleDashed,
    ShieldAlert,
  } from '@lucide/svelte';
  import { daemon } from '../lib/daemonClient.svelte';
  import { mock } from '../lib/mockMachine.svelte';
  import type { WorkflowStepDto } from '../lib/profileTypes';
  import type { DiagramKind } from './TechnicalDiagram.svelte';

  let { onOpenDiagram }: { onOpenDiagram: (kind: DiagramKind) => void } = $props();

  let expanded = $state(false);

  // En mode bureau Tauri, utilise directement les étapes évaluées par `fabsbp-daemon`.
  // En mode maquette navigateur, dérive les mêmes étapes depuis `mock` pour garder la démo cohérente.
  const allPreSteps = $derived.by<WorkflowStepDto[]>(() => {
    if (daemon.isTauri && mock.workflow.pre_job_steps.length > 0) {
      return mock.workflow.pre_job_steps;
    }
    const surfaceLbl = mock.loadedJob?.declaredZSurface === 'stock_top' ? 'Dessus du brut' : 'Plateau / martyr';
    return [
      {
        index: 0,
        action_kind: 'verify_homing_xy',
        title: 'Référencement machine XY',
        detail: 'Fins de course X (IN2) et Y (IN3)',
        required_authority: 'Level0OfflineOnly',
        diagram_kind: 'axes',
        status: mock.xyHomed ? { state: 'satisfied' } : { state: 'pending' },
        executed_at_ms: null,
      },
      {
        index: 1,
        action_kind: 'verify_xy_origin',
        title: 'Origine travail X0 / Y0',
        detail: 'Définir X0 et Y0 indépendamment de Z0',
        required_authority: 'Level0OfflineOnly',
        diagram_kind: 'xy_origin',
        status: mock.xOriginTrusted && mock.yOriginTrusted ? { state: 'satisfied' } : { state: 'pending' },
        executed_at_ms: null,
      },
      {
        index: 2,
        action_kind: 'establish_z_reference',
        title: `Référence Z0 (${surfaceLbl})`,
        detail: `Palper ou définir Z0 sur ${surfaceLbl}`,
        required_authority: 'Level5ManualMotion',
        diagram_kind: 'z_plate',
        status: !mock.zRefTrusted
          ? { state: 'invalidated', reason: 'Z0 à établir ou re-palper' }
          : mock.zSurfaceMismatch
            ? { state: 'blocked', reason: `Le fichier attend Z0 sur « ${surfaceLbl} »` }
            : { state: 'satisfied' },
        executed_at_ms: null,
      },
    ];
  });

  const remainingSteps = $derived(allPreSteps.filter((s) => s.status.state !== 'satisfied'));

  // Met en avant d'abord une étape bloquée ou invalidée (ex. discordance Z0 ou après changement d'outil).
  const headlineStep = $derived.by<WorkflowStepDto | null>(() => {
    if (remainingSteps.length === 0) return null;
    return (
      remainingSteps.find((s) => s.status.state === 'blocked') ??
      remainingSteps.find((s) => s.status.state === 'invalidated') ??
      remainingSteps[0]
    );
  });

  $effect(() => {
    if (remainingSteps.length === 0 && expanded) {
      expanded = false;
    }
  });

  function stepReason(step: WorkflowStepDto): string | null {
    if (step.status.state === 'blocked' || step.status.state === 'invalidated') {
      return step.status.reason;
    }
    return null;
  }

  function stepButtonLabel(step: WorkflowStepDto): string {
    switch (step.action_kind) {
      case 'confirm_tool_and_fixtures':
      case 'operator_confirmation':
        return 'Confirmer';
      case 'verify_homing_xy':
        return 'Référencer XY';
      case 'verify_xy_origin':
        return 'Valider X0/Y0';
      case 'establish_z_reference':
        return 'Palper Z';
      default:
        return 'Exécuter';
    }
  }

  function runStep(step: WorkflowStepDto, e: MouseEvent) {
    e.stopPropagation();
    if (daemon.isTauri) {
      void mock.runWorkflowStep('pre_job', step.index);
      return;
    }
    if (step.action_kind === 'verify_homing_xy') mock.homeXY();
    else if (step.action_kind === 'verify_xy_origin') {
      mock.setManualZero('x');
      mock.setManualZero('y');
    } else if (step.action_kind === 'establish_z_reference') {
      if (mock.loadedJob) mock.setZSurface(mock.loadedJob.declaredZSurface);
      mock.probeZPlate();
    } else if (step.action_kind === 'start_dust_extraction') {
      if (!mock.dustActive) mock.toggleDust();
    }
  }
</script>

{#if !mock.expertMode && mock.loadedJob !== null && mock.situation !== 'running'}
  {#if headlineStep}
    {@const hReason = stepReason(headlineStep)}
    <div
      class="guide-wrap"
      class:bad={headlineStep.status.state === 'blocked'}
      class:inv={headlineStep.status.state === 'invalidated'}
    >
      <div
        class="guide-bar"
        role="button"
        tabindex="0"
        aria-expanded={expanded}
        onclick={() => (expanded = !expanded)}
        onkeydown={(e) => {
          if (e.key === 'Enter' || e.key === ' ') {
            e.preventDefault();
            expanded = !expanded;
          }
        }}
      >
        <div class="g-icon">
          {#if headlineStep.status.state === 'blocked'}
            <ShieldAlert size={15} />
          {:else if headlineStep.status.state === 'invalidated'}
            <AlertTriangle size={15} />
          {:else}
            <CircleDashed size={15} />
          {/if}
        </div>

        <span class="g-count tabular">
          {remainingSteps.length === 1 ? '1 étape restante' : `${remainingSteps.length} étapes restantes`}
        </span>

        <div class="g-copy">
          <strong>{headlineStep.title}</strong>
          <span class="g-sub">{hReason ?? headlineStep.detail}</span>
        </div>

        <div class="g-actions">
          {#if headlineStep.diagram_kind}
            <button
              type="button"
              class="btn sm quiet"
              onclick={(e) => {
                e.stopPropagation();
                onOpenDiagram(headlineStep.diagram_kind as DiagramKind);
              }}
            >
              <BookOpen size={12} />Schéma
            </button>
          {/if}
          <button
            type="button"
            class="btn sm primary"
            onclick={(e) => runStep(headlineStep, e)}
          >
            {stepButtonLabel(headlineStep)}
          </button>
          <span class="chev" aria-hidden="true">
            {#if expanded}<ChevronUp size={14} />{:else}<ChevronDown size={14} />{/if}
          </span>
        </div>
      </div>

      {#if expanded}
        <div class="guide-drawer">
          <div class="drawer-hint">
            À faire avant de démarrer (dans l’ordre de ton choix — chaque étape validée disparaît automatiquement) :
          </div>
          <ul class="rem-list">
            {#each remainingSteps as step (step.index)}
              {@const r = stepReason(step)}
              <li
                class="rem-item"
                class:bad={step.status.state === 'blocked'}
                class:inv={step.status.state === 'invalidated'}
              >
                <div class="rem-copy">
                  <strong>{step.title}</strong>
                  <span>{r ?? step.detail}</span>
                </div>
                <div class="rem-btns">
                  {#if step.diagram_kind}
                    <button
                      type="button"
                      class="btn sm quiet"
                      onclick={(e) => {
                        e.stopPropagation();
                        onOpenDiagram(step.diagram_kind as DiagramKind);
                      }}
                    >
                      <BookOpen size={11} />Schéma
                    </button>
                  {/if}
                  <button type="button" class="btn sm primary" onclick={(e) => runStep(step, e)}>
                    {stepButtonLabel(step)}
                  </button>
                </div>
              </li>
            {/each}
          </ul>
        </div>
      {/if}
    </div>
  {:else}
    <div class="guide-ready">
      <CheckCircle2 size={14} />
      <span>Prêt à démarrer — toutes les vérifications avant découpe sont validées.</span>
    </div>
  {/if}
{/if}

<style>
  .guide-wrap {
    border-radius: var(--radius-lg);
    border: 1px solid var(--border-strong);
    background: var(--bg-panel);
    overflow: hidden;
  }

  .guide-wrap.inv {
    border-color: var(--warning-border);
    background: var(--warning-tint);
  }

  .guide-wrap.bad {
    border-color: var(--danger-border);
    background: var(--danger-tint);
  }

  .guide-bar {
    display: flex;
    align-items: center;
    gap: var(--s2);
    padding: 7px var(--s3);
    cursor: pointer;
    user-select: none;
  }

  .guide-bar:hover {
    background: var(--bg-hover);
  }

  .g-icon {
    display: grid;
    place-items: center;
    color: var(--accent-text);
  }

  .guide-wrap.inv .g-icon {
    color: var(--warning);
  }

  .guide-wrap.bad .g-icon {
    color: var(--danger-text);
  }

  .g-count {
    padding: 2px 7px;
    border-radius: 999px;
    background: var(--accent-tint);
    color: var(--accent-text);
    font-size: 10.5px;
    font-weight: 700;
    white-space: nowrap;
  }

  .guide-wrap.inv .g-count {
    background: var(--bg-panel);
    color: var(--warning);
  }

  .guide-wrap.bad .g-count {
    background: var(--bg-panel);
    color: var(--danger-text);
  }

  .g-copy {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: baseline;
    gap: 8px;
    flex-wrap: wrap;
    font-size: var(--fs-sm);
  }

  .g-sub {
    font-size: var(--fs-xs);
    color: var(--text-secondary);
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .guide-wrap.bad .g-sub {
    color: var(--danger-text);
    font-weight: 500;
  }

  .g-actions {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    flex-shrink: 0;
  }

  .chev {
    display: grid;
    place-items: center;
    color: var(--text-muted);
  }

  .guide-drawer {
    display: grid;
    gap: 6px;
    padding: 8px var(--s3) 10px;
    border-top: 1px solid var(--border);
    background: var(--bg-inset);
  }

  .drawer-hint {
    font-size: var(--fs-xs);
    color: var(--text-secondary);
  }

  .rem-list {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    gap: 5px;
  }

  .rem-item {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--s2);
    padding: 6px 8px;
    border-radius: var(--radius);
    border: 1px solid var(--border);
    background: var(--bg-panel);
  }

  .rem-item.inv {
    border-color: var(--warning-border);
  }

  .rem-item.bad {
    border-color: var(--danger-border);
  }

  .rem-copy {
    display: grid;
    gap: 2px;
    min-width: 0;
    font-size: var(--fs-xs);
  }

  .rem-copy span {
    color: var(--text-secondary);
  }

  .rem-item.bad .rem-copy span {
    color: var(--danger-text);
  }

  .rem-btns {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    flex-shrink: 0;
  }

  .guide-ready {
    display: flex;
    align-items: center;
    gap: 7px;
    padding: 5px var(--s3);
    border-radius: var(--radius-lg);
    border: 1px solid var(--success-border);
    background: var(--success-tint);
    color: var(--success);
    font-size: var(--fs-xs);
    font-weight: 600;
  }
</style>
