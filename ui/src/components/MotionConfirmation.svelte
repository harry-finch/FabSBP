<script lang="ts">
  import { AlertTriangle, OctagonX } from '@lucide/svelte';
  import { mock, type SafetyConfirmation, type ZSurface } from '../lib/mockMachine.svelte';
  import { t } from '../lib/i18n.svelte';
  import { ui } from '../lib/ui.svelte';
  import Dialog from './Dialog.svelte';

  let { prompt }: { prompt: SafetyConfirmation } = $props();
  const surfaceName = (surface: ZSurface) =>
    t(surface === 'stock_top' ? 'zero.surfaceStock' : 'zero.surfaceSpoilboard');

  function cancel() {
    if (mock.confirmation === prompt) mock.finishConfirmation(false);
  }

  $effect(() => {
    if (mock.confirmation === prompt && !prompt.isCurrent()) {
      cancel();
      ui.toast(t('confirmMotion.expired'));
    }
  });
</script>

<Dialog
  title={t(
    prompt.kind === 'probe'
      ? 'confirmMotion.probeTitle'
      : prompt.kind === 'spindle'
        ? 'confirmMotion.spindleTitle'
        : 'confirmMotion.startTitle',
  )}
  width={460}
  onclose={cancel}
>
  {#if prompt.kind === 'probe'}
    <p>{t('confirmMotion.surface')} · <strong>{surfaceName(prompt.surface)}</strong></p>
    {#if prompt.expected && prompt.expected !== prompt.surface}
      <p class="warning" role="alert">
        <AlertTriangle size={16} aria-hidden="true" />
        {t(mock.liveMode && mock.liveDryRunUnlocked ? 'confirmMotion.dryMismatch' : 'confirmMotion.mismatch', {
          expected: surfaceName(prompt.expected),
        })}
      </p>
    {/if}
    <label class="check">
      <input type="checkbox" bind:checked={prompt.plateAndClip} />
      {t('confirmMotion.plate')}
    </label>
    <fieldset>
      <legend>{t('confirmMotion.position')}</legend>
      {#each ['stock_top', 'spoilboard'] as surface (surface)}
        <label class="choice">
          <input type="radio" name="observed-z-surface" value={surface}
            checked={prompt.observed === surface}
            onchange={() => { if (prompt.kind === 'probe') prompt.observed = surface as ZSurface; }} />
          {surfaceName(surface as ZSurface)}
        </label>
      {/each}
    </fieldset>
    {#if prompt.observed && prompt.observed !== prompt.surface}
      <p class="warning" role="alert">
        <AlertTriangle size={16} aria-hidden="true" />{t('confirmMotion.misplaced', {
          observed: surfaceName(prompt.observed), expected: surfaceName(prompt.surface),
        })}
      </p>
    {/if}
  {:else if prompt.kind === 'spindle'}
    <p>
      {t('confirmMotion.spindleContext')}
      {#if prompt.rpm}
        · <strong>{prompt.rpm} tr/min</strong>
      {/if}
    </p>
    <label class="check">
      <input type="checkbox" bind:checked={prompt.clearZone} />
      {t('confirmMotion.spindleClearZone')}
    </label>
    <label class="check">
      <input type="checkbox" bind:checked={prompt.protection} />
      {t('confirmMotion.protection')}
    </label>
    <label class="check">
      <input type="checkbox" bind:checked={prompt.emergencyStop} />
      {t('confirmMotion.emergencyStop')}
    </label>
  {:else}
    <p>{t(mock.liveMode ? 'confirmMotion.dryRun' : 'confirmMotion.simulation')} · <strong>{prompt.file}</strong></p>
    <label class="check">
      <input type="checkbox" bind:checked={prompt.protection} />
      {t('confirmMotion.protection')}
    </label>
    <label class="check">
      <input type="checkbox" bind:checked={prompt.emergencyStop} />
      {t('confirmMotion.emergencyStop')}
    </label>
    {#if prompt.spindleKeyMode !== null}
      <label class="check">
        <input type="checkbox" bind:checked={prompt.spindleKey} />
        {t(prompt.spindleKeyMode === 'off' ? 'confirmMotion.spindleKeyOff' : 'confirmMotion.spindleKeyOn')}
      </label>
      <p class="note">{t('confirmMotion.spindleKeyNote')}</p>
    {/if}
  {/if}

  {#snippet footer()}
    {#if mock.canStop}
      <button class="btn safety-stop stop" type="button" onclick={() => mock.requestStop()}>
        <OctagonX size={15} />{t('safety.stop')}
      </button>
    {/if}
    <button class="btn" type="button" onclick={cancel}>{t('common.cancel')}</button>
    <button class="btn primary" type="button" disabled={!mock.confirmationReady}
      onclick={() => mock.finishConfirmation(true)}>
      {t(
        prompt.kind === 'probe'
          ? 'confirmMotion.probeAction'
          : prompt.kind === 'spindle'
            ? 'confirmMotion.spindleAction'
            : mock.liveMode
              ? 'confirmMotion.startDryRun'
              : 'confirmMotion.startSim',
      )}
    </button>
  {/snippet}
</Dialog>

<style>
  p { margin: 0; overflow-wrap: anywhere; }
  .check, .choice { display: flex; align-items: baseline; gap: var(--s2); cursor: pointer; }
  .check { padding-block: var(--s1); }
  input { margin: 0; flex: none; accent-color: var(--accent); }
  fieldset { margin: 0; padding: 0; border: 0; }
  legend { padding: 0; font-weight: 600; }
  .choice { display: inline-flex; margin: var(--s1) var(--s3) 0 0; }
  .warning {
    display: flex;
    align-items: baseline;
    gap: var(--s2);
    padding: var(--s2);
    border: 1px solid var(--warning-border);
    border-radius: var(--radius);
    background: var(--warning-tint);
  }
  .warning :global(svg) { align-self: flex-start; flex: none; color: var(--warning); }
  .note { font-size: var(--fs-sm); color: var(--text-secondary); }
  .stop { margin-right: auto; }
</style>
