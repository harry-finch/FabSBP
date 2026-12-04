<script lang="ts">
  // Barre d'état : pastille d'état du départ/exécution, libellé explicite,
  // état de connexion séparé et mode d'exploitation (`R-040`).
  // Toujours discrète : 24 px, texte muted, séparateurs fins.
  import type { Snippet } from 'svelte';
  import { t } from '../lib/i18n.svelte';

  let {
    state = 'ready',
    label,
    version,
    children,
    right,
  }: {
    state?: 'loading' | 'ready' | 'warning' | 'failed';
    label?: string;
    version?: string;
    /** Éléments à gauche, après l'état (chacun précédé de <span class="sep">). */
    children?: Snippet;
    right?: Snippet;
  } = $props();

  const resolvedLabel = $derived(
    label ?? t(`status.${state === 'warning' ? 'loading' : state}`),
  );
</script>

<footer class="status">
  <span
    class="dot"
    class:off={state === 'failed'}
    class:wait={state === 'loading' || state === 'warning'}
  ></span>
  <span class="state-lbl" class:warn={state === 'warning'} class:fail={state === 'failed'}>
    {resolvedLabel}
  </span>
  {#if version}
    <span class="sep"></span>
    <span>{t('status.engine', { v: version })}</span>
  {/if}
  {@render children?.()}
  <span class="grow"></span>
  {@render right?.()}
</footer>

<style>
  .status {
    display: flex;
    align-items: center;
    gap: var(--s2);
    height: 24px;
    padding: 0 var(--s3);
    background: var(--bg-chrome);
    border-top: 1px solid var(--border);
    color: var(--text-muted);
    font-size: var(--fs-xs);
    white-space: nowrap;
    overflow: hidden;
  }

  .dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--success);
    flex: none;
  }

  .dot.wait {
    background: var(--warning);
  }

  .dot.off {
    background: var(--danger);
  }

  .state-lbl {
    color: var(--text-secondary);
    font-weight: 500;
  }

  .state-lbl.warn {
    color: var(--warning);
  }

  .state-lbl.fail {
    color: var(--danger-text);
    font-weight: 600;
  }

  .status :global(.sep) {
    width: 1px;
    height: 12px;
    background: var(--border-strong);
    flex: none;
  }

  .grow {
    flex: 1;
  }
</style>
