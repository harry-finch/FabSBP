<script lang="ts">
  // Section repliable d'un panneau : titre discret en petites capitales,
  // numéro d'étape optionnel, actions à droite, épinglage optionnel (`R-038`)
  // et badge d'état visible même section repliée (`R-039`).
  // En mode Guidé, l'état suit les préférences mémorisées puis le défaut de phase.
  import { ChevronRight, Pin } from '@lucide/svelte';
  import type { Snippet } from 'svelte';
  import { panelPrefs, type CockpitPhase } from '../lib/panelPrefs.svelte';
  import { t } from '../lib/i18n.svelte';
  import { tip } from '../lib/tip';

  let {
    id,
    title,
    step,
    open: initiallyOpen = true,
    phase = 'prep',
    expertMode = false,
    pinnable = false,
    collapsedBadge,
    actions,
    children,
  }: {
    id: string;
    title: string;
    step?: number;
    open?: boolean;
    phase?: CockpitPhase;
    expertMode?: boolean;
    pinnable?: boolean;
    collapsedBadge?: Snippet;
    actions?: Snippet;
    children: Snippet;
  } = $props();

  const pinned = $derived(pinnable && panelPrefs.isPinned(id));
  const open = $derived(panelPrefs.isOpen(id, phase, expertMode, initiallyOpen));

  function toggle() {
    panelPrefs.setOpen(id, !open, phase, expertMode);
  }

  function togglePin() {
    panelPrefs.togglePin(id);
  }
</script>

<section class="section" data-section-id={id} class:open class:pinned>
  <header>
    <button class="toggle" type="button" aria-expanded={open} onclick={toggle}>
      <ChevronRight size={14} class="chev" />
      {#if step}<span class="step">{step}</span>{/if}
      <span class="title">{title}</span>
    </button>
    {#if !open && collapsedBadge}
      <div class="collapsed-badge">{@render collapsedBadge()}</div>
    {/if}
    {#if pinnable}
      <button
        class="pin-btn"
        class:on={pinned}
        type="button"
        aria-pressed={pinned}
        aria-label={pinned ? t('panels.unpinJog') : t('panels.pinJog')}
        use:tip={pinned ? t('panels.unpinJog') : t('panels.pinJog')}
        onclick={togglePin}
      >
        <Pin size={12} />
        {#if pinned}<span class="pin-lbl">{t('panels.jogPinned')}</span>{/if}
      </button>
    {/if}
    {#if actions}<div class="actions">{@render actions()}</div>{/if}
  </header>
  {#if open}
    <div class="body">{@render children()}</div>
  {/if}
</section>

<style>
  .section {
    border-bottom: 1px solid var(--divider);
  }

  header {
    display: flex;
    align-items: center;
    gap: 4px;
    height: 34px;
    padding-right: var(--s2);
  }

  .toggle {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 6px;
    height: 100%;
    padding: 0 var(--s3);
    background: none;
    border: 0;
    text-align: left;
    color: var(--text-section);
  }

  .toggle:hover {
    color: var(--text-primary);
  }

  .toggle :global(.chev) {
    transition: transform 120ms;
    flex: none;
    color: var(--text-muted);
  }

  .open .toggle :global(.chev) {
    transform: rotate(90deg);
  }

  .step {
    display: inline-grid;
    place-items: center;
    flex: none;
    width: 16px;
    height: 16px;
    border-radius: 50%;
    border: 1px solid var(--border-strong);
    font-size: 9.5px;
    font-weight: 600;
    color: var(--text-secondary);
  }

  .title {
    font-size: var(--fs-xs);
    font-weight: 600;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .collapsed-badge {
    flex: none;
    display: flex;
    align-items: center;
  }

  .pin-btn {
    display: inline-flex;
    align-items: center;
    gap: 3px;
    height: 22px;
    padding: 0 6px;
    border-radius: var(--radius);
    border: 1px solid transparent;
    background: none;
    color: var(--text-muted);
    font-size: 10px;
    font-weight: 600;
    flex: none;
  }

  .pin-btn:hover {
    color: var(--text-primary);
    background: var(--bg-hover);
  }

  .pin-btn.on {
    border-color: var(--accent);
    background: var(--accent-tint);
    color: var(--accent-text);
  }

  .pin-lbl {
    letter-spacing: 0.02em;
  }

  .actions {
    display: flex;
    gap: 2px;
  }

  .body {
    padding: 2px var(--s3) var(--s3);
    display: flex;
    flex-direction: column;
    gap: var(--s2);
  }
</style>
