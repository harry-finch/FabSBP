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
        : prompt.kind === 'unlock_l7'
          ? 'confirmMotion.unlockLevel7Title'
          : prompt.kind === 'apply_preset'
            ? 'confirmMotion.applyPresetTitle'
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
      {prompt.liveLevel7
        ? 'Broche HSD réelle · OUT1/OUT4 + COM7 (LEVEL 7 — M15 · rotation non mesurée)'
        : t('confirmMotion.spindleContext')}
      {#if !prompt.liveLevel7 && prompt.rpm}
        · <strong>{prompt.rpm} tr/min</strong>
      {/if}
    </p>
    {#if prompt.liveLevel7}
      <label class="rpm-field">
        <span>Consigne COM7 (tr/min, 6 000–18 000)</span>
        <input
          type="number"
          min="6000"
          max="18000"
          step="500"
          bind:value={prompt.rpm}
        />
      </label>
    {/if}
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
    {#if prompt.liveLevel7}
      <label class="check">
        <input type="checkbox" bind:checked={prompt.spindleKey} />
        {t('confirmMotion.spindleKeyOn')}
      </label>
      <p class="note">{t('confirmMotion.spindleKeyNote')}</p>
    {/if}
  {:else if prompt.kind === 'unlock_l7'}
    <p>{t('confirmMotion.unlockLevel7Desc')}</p>
    <label class="check">
      <input type="checkbox" bind:checked={prompt.m14Validated} />
      {t('confirmMotion.unlockLevel7M14')}
    </label>
    <label class="check">
      <input type="checkbox" bind:checked={prompt.noCutter} />
      {t('confirmMotion.unlockLevel7NoCutter')}
    </label>
    <label class="check">
      <input type="checkbox" bind:checked={prompt.supervision} />
      {t('confirmMotion.unlockLevel7Supervision')}
    </label>
    <label class="check">
      <input type="checkbox" bind:checked={prompt.emergencyStop} />
      {t('confirmMotion.emergencyStop')}
    </label>
  {:else if prompt.kind === 'apply_preset'}
    <p><strong>{prompt.presetName}</strong> · X = {prompt.machineX.toFixed(2)} mm, Y = {prompt.machineY.toFixed(2)} mm</p>
    {#if prompt.isLegacy}
      <p class="warning" role="alert">
        <AlertTriangle size={16} aria-hidden="true" />
        {t('confirmMotion.applyPresetLegacy')}
      </p>
    {/if}
    {#if prompt.otherProfileId}
      <p class="warning" role="alert">
        <AlertTriangle size={16} aria-hidden="true" />
        {t('confirmMotion.applyPresetOtherProfile', { profile: prompt.otherProfileId })}
      </p>
    {/if}
    <label class="check">
      <input type="checkbox" bind:checked={prompt.confirmed} />
      {t('confirmMotion.applyPresetCheck', {
        x: prompt.machineX.toFixed(2),
        y: prompt.machineY.toFixed(2),
      })}
    </label>
  {:else}
    <p>
      {t(
        prompt.executionMode === 'live_spindle_l7'
          ? 'confirmMotion.liveSpindleL7'
          : prompt.executionMode === 'guided_recovery_l6'
            ? 'confirmMotion.guidedRecoveryL6'
            : prompt.executionMode === 'live_dry_run_l6'
              ? 'confirmMotion.dryRun'
              : 'confirmMotion.simulation',
      )} · <strong>{prompt.file}</strong>
    </p>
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
            : prompt.kind === 'unlock_l7'
              ? 'confirmMotion.unlockLevel7Action'
              : prompt.kind === 'apply_preset'
                ? 'confirmMotion.applyPresetAction'
                : prompt.executionMode === 'live_spindle_l7'
                ? 'confirmMotion.startLevel7'
                : prompt.executionMode === 'guided_recovery_l6'
                  ? 'confirmMotion.startGuidedRecovery'
                  : prompt.executionMode === 'live_dry_run_l6'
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
  .rpm-field {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--s2);
    font-size: var(--fs-sm);
  }
  .rpm-field input {
    width: 110px;
    height: 28px;
    padding: 0 8px;
    border-radius: var(--radius);
    border: 1px solid var(--border-strong);
    background: var(--bg-control);
    color: var(--text-primary);
    font-variant-numeric: tabular-nums;
  }
  .stop { margin-right: auto; }
</style>
