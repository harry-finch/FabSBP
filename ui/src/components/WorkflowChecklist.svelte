<script lang="ts">
  // Parcours guidé actif Avant tâche · Changement d’outil · Fin de tâche (`M9A` / `R-012`).
  // Chaque étape est couplée à la vraie confiance machine (`MachineState`) — jamais de
  // cases cochées aveuglément — avec schémas techniques directs et journal horodaté.
  import {
    AlertTriangle,
    BookOpen,
    CheckCircle2,
    CircleDashed,
    Clock,
    Play,
    ShieldAlert,
    Wrench,
  } from '@lucide/svelte';
  import { mock } from '../lib/mockMachine.svelte';
  import {
    authorityShortBadge,
    type WorkflowSequenceKind,
    type WorkflowStepDto,
  } from '../lib/profileTypes';
  import type { DiagramKind } from './TechnicalDiagram.svelte';

  let { onOpenDiagram }: { onOpenDiagram: (kind: DiagramKind) => void } = $props();

  let activeTab = $state<WorkflowSequenceKind>('pre_job');
  let showLog = $state(false);

  const preSteps = $derived(mock.workflow.pre_job_steps);
  const tcSteps = $derived(mock.workflow.tool_change_steps);
  const postSteps = $derived(mock.workflow.post_job_steps);

  const preDoneCount = $derived(preSteps.filter((s) => s.status.state === 'satisfied').length);
  const visibleSteps = $derived<WorkflowStepDto[]>(
    activeTab === 'pre_job' ? preSteps : activeTab === 'tool_change' ? tcSteps : postSteps,
  );

  function formatMs(ms: number): string {
    const s = Math.floor(ms / 1000);
    const rem = ms % 1000;
    return `${String(s).padStart(2, '0')}.${String(Math.floor(rem / 100))}s`;
  }

  function stepStatusReason(step: WorkflowStepDto): string | null {
    if (step.status.state === 'blocked' || step.status.state === 'invalidated') {
      return step.status.reason;
    }
    return null;
  }
</script>

<div class="wf">
  <div class="wf-tabs" role="tablist" aria-label="Séquences atelier">
    <button
      type="button"
      role="tab"
      aria-selected={activeTab === 'pre_job'}
      class="wtab"
      class:on={activeTab === 'pre_job'}
      onclick={() => (activeTab = 'pre_job')}
    >
      <span>Avant tâche</span>
      <span class="cnt tabular" class:ok={mock.workflow.pre_job_ready && preSteps.length > 0}>
        {preDoneCount}/{preSteps.length}
      </span>
    </button>

    <button
      type="button"
      role="tab"
      aria-selected={activeTab === 'tool_change'}
      class="wtab"
      class:on={activeTab === 'tool_change'}
      onclick={() => (activeTab = 'tool_change')}
    >
      <span>Outil</span>
    </button>

    <button
      type="button"
      role="tab"
      aria-selected={activeTab === 'post_job'}
      class="wtab"
      class:on={activeTab === 'post_job'}
      onclick={() => (activeTab = 'post_job')}
    >
      <span>Fin</span>
    </button>
  </div>

  {#if activeTab === 'tool_change'}
    <button
      type="button"
      class="btn sm full tc-btn"
      disabled={mock.situation === 'running'}
      onclick={() => void mock.triggerToolChange()}
    >
      <Wrench size={12} />Déclarer un changement d’outil (invalide Z0 seul)
    </button>
  {:else if activeTab === 'post_job'}
    <button
      type="button"
      class="btn sm primary full"
      disabled={mock.situation === 'running'}
      onclick={() => void mock.runPostJobSequence()}
    >
      <Play size={12} />Exécuter toute la séquence fin de tâche
    </button>
  {/if}

  {#if visibleSteps.length === 0}
    <p class="empty-note">Aucune étape définie dans le profil actif pour cette séquence.</p>
  {:else}
    <ol class="step-list">
      {#each visibleSteps as step (activeTab + ':' + step.index)}
        {@const reason = stepStatusReason(step)}
        <li
          class="step-item"
          class:ok={step.status.state === 'satisfied'}
          class:bad={step.status.state === 'blocked'}
          class:inv={step.status.state === 'invalidated'}
        >
          <div class="s-icon">
            {#if step.status.state === 'satisfied'}
              <CheckCircle2 size={14} />
            {:else if step.status.state === 'blocked'}
              <ShieldAlert size={14} />
            {:else if step.status.state === 'invalidated'}
              <AlertTriangle size={14} />
            {:else}
              <CircleDashed size={14} />
            {/if}
          </div>

          <div class="s-body">
            <div class="s-top">
              <strong>{step.title}</strong>
              <span class="auth-tag">{authorityShortBadge(step.required_authority)}</span>
            </div>
            <p class="s-desc">{step.detail}</p>
            {#if reason}
              <p class="s-reason">{reason}</p>
            {/if}
            <div class="s-actions">
              <button
                type="button"
                class="btn sm"
                class:primary={step.status.state !== 'satisfied'}
                disabled={mock.situation === 'running'}
                onclick={() => void mock.runWorkflowStep(activeTab, step.index)}
              >
                {step.status.state === 'satisfied' ? 'Refaire' : 'Exécuter'}
              </button>
              {#if step.diagram_kind}
                <button
                  type="button"
                  class="btn sm quiet"
                  onclick={() => onOpenDiagram(step.diagram_kind as DiagramKind)}
                >
                  <BookOpen size={11} />Schéma
                </button>
              {/if}
            </div>
          </div>
        </li>
      {/each}
    </ol>
  {/if}

  <div class="wf-foot">
    <span class="retract-hint">
      Post-palpage Z :
      <strong>{mock.workflow.post_probe_retract === 'top_limit_switch' ? 'Fin de course Z haut' : 'Hauteur SafeZ'}</strong>
    </span>
    <button type="button" class="log-toggle" onclick={() => (showLog = !showLog)}>
      <Clock size={11} />
      Journal ({mock.workflow.recent_log.length})
    </button>
  </div>

  {#if showLog}
    <div class="log-box">
      {#if mock.workflow.recent_log.length === 0}
        <span class="empty-note">Aucune étape exécutée pour l’instant.</span>
      {:else}
        {#each [...mock.workflow.recent_log].reverse().slice(0, 8) as entry, i (entry.timestamp_ms + '-' + i)}
          <div class="log-row">
            <span class="ltime tabular">{formatMs(entry.timestamp_ms)}</span>
            <span class="ldetail">{entry.detail}</span>
          </div>
        {/each}
      {/if}
    </div>
  {/if}
</div>

<style>
  .wf {
    display: grid;
    gap: 8px;
  }

  .wf-tabs {
    display: grid;
    grid-template-columns: 1.4fr 1fr 1fr;
    gap: 3px;
    padding: 2px;
    background: var(--bg-inset);
    border: 1px solid var(--border);
    border-radius: var(--radius);
  }

  .wtab {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 5px;
    padding: 4px 6px;
    border: 0;
    border-radius: calc(var(--radius) - 2px);
    background: transparent;
    color: var(--text-secondary);
    font-size: var(--fs-xs);
    font-weight: 600;
    cursor: pointer;
  }

  .wtab.on {
    background: var(--bg-elevated);
    color: var(--text-primary);
    box-shadow: inset 0 0 0 1px var(--border-strong);
  }

  .cnt {
    padding: 0 5px;
    border-radius: 999px;
    font-size: 10px;
    background: var(--warning-tint);
    color: var(--warning);
  }

  .cnt.ok {
    background: var(--success-tint);
    color: var(--success);
  }

  .full {
    width: 100%;
    justify-content: center;
  }

  .tc-btn {
    border-color: var(--warning-border);
    background: var(--warning-tint);
    color: var(--warning);
  }

  .step-list {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    gap: 6px;
  }

  .step-item {
    display: grid;
    grid-template-columns: 18px 1fr;
    gap: 6px;
    padding: 7px 8px;
    border-radius: var(--radius);
    border: 1px solid var(--border);
    background: var(--bg-inset);
  }

  .step-item.ok {
    border-color: var(--success-border);
    background: var(--success-tint);
  }

  .step-item.inv {
    border-color: var(--warning-border);
    background: var(--warning-tint);
  }

  .step-item.bad {
    border-color: var(--danger-border);
    background: var(--danger-tint);
  }

  .s-icon {
    padding-top: 2px;
    color: var(--text-muted);
  }

  .step-item.ok .s-icon {
    color: var(--success);
  }

  .step-item.inv .s-icon {
    color: var(--warning);
  }

  .step-item.bad .s-icon {
    color: var(--danger-text);
  }

  .s-body {
    display: grid;
    gap: 3px;
    min-width: 0;
  }

  .s-top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
    font-size: var(--fs-xs);
  }

  .auth-tag {
    padding: 0 5px;
    border-radius: 999px;
    border: 1px solid var(--border-strong);
    background: var(--bg-panel);
    color: var(--text-muted);
    font-size: 9.5px;
    font-weight: 700;
  }

  .s-desc {
    margin: 0;
    font-size: 11px;
    color: var(--text-secondary);
    line-height: 1.35;
  }

  .s-reason {
    margin: 0;
    font-size: 11px;
    font-weight: 600;
    color: var(--danger-text);
  }

  .step-item.inv .s-reason {
    color: var(--warning);
  }

  .s-actions {
    display: flex;
    align-items: center;
    gap: 4px;
    margin-top: 2px;
  }

  .wf-foot {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
    font-size: 10.5px;
    color: var(--text-secondary);
  }

  .log-toggle {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    border: 1px solid var(--border);
    background: var(--bg-inset);
    color: var(--text-secondary);
    border-radius: var(--radius);
    padding: 2px 6px;
    font-size: 10.5px;
    cursor: pointer;
  }

  .log-box {
    display: grid;
    gap: 4px;
    padding: 6px 8px;
    border-radius: var(--radius);
    border: 1px solid var(--border);
    background: var(--bg-inset);
    max-height: 120px;
    overflow: auto;
    font-size: 10.5px;
  }

  .log-row {
    display: grid;
    grid-template-columns: 44px 1fr;
    gap: 6px;
    color: var(--text-primary);
  }

  .ltime {
    color: var(--text-muted);
    font-family: var(--font-mono);
  }

  .empty-note {
    margin: 0;
    font-size: var(--fs-xs);
    color: var(--text-muted);
  }
</style>
