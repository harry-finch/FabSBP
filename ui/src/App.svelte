<script lang="ts">
  // Maquette interactive FabSBP — Ouverture M7B (R-027) :
  // Comparaison en direct de 2 variantes d'agencement du poste de conduite
  // (Variante A : Cockpit 3 colonnes Fab vs Variante B : Pupitre panoramique +
  // bandeau de sécurité) avant réalisation complète des 7 scénarios M7B.
  import AppBar from './components/AppBar.svelte';
  import StatusBar from './components/StatusBar.svelte';
  import Section from './components/Section.svelte';
  import Alerts from './components/Alerts.svelte';
  import Dialog from './components/Dialog.svelte';
  import SafetyCluster from './components/SafetyCluster.svelte';
  import CoordinatesReadout from './components/CoordinatesReadout.svelte';
  import TrustStrip from './components/TrustStrip.svelte';
  import ToolpathCanvas from './components/ToolpathCanvas.svelte';
  import ProgressFooter from './components/ProgressFooter.svelte';
  import JogPad from './components/JogPad.svelte';
  import { Crosshair, FlaskConical, Home, RotateCcw, Target } from '@lucide/svelte';
  import { ui } from './lib/ui.svelte';
  import { t } from './lib/i18n.svelte';
  import { tip } from './lib/tip';
  import { mock, type SimSituation } from './lib/mockMachine.svelte';

  const situations: SimSituation[] = ['ready', 'running', 'paused', 'alarm'];

  const activeAlerts = $derived.by(() => {
    if (mock.situation === 'alarm') {
      return [{ code: 'IN4_STOP', severity: 'error' as const, message: t('panels.alarmMsg') }];
    }
    if (mock.situation === 'paused') {
      return [{ code: 'HOLD_CONFIRMED', severity: 'warning' as const, message: t('panels.pausedMsg') }];
    }
    return [{ code: 'PLAN_READY', severity: 'info' as const, message: t('panels.readyMsg') }];
  });

  function onKeydown(e: KeyboardEvent) {
    const el = e.target as HTMLElement | null;
    if (
      ui.help ||
      (el && (el.tagName === 'INPUT' || el.tagName === 'TEXTAREA' || el.tagName === 'SELECT' || el.isContentEditable))
    ) {
      return;
    }
    if (e.key === '?') {
      ui.help = true;
      return;
    }
    if (e.code === 'Space' && mock.canPause) {
      e.preventDefault();
      mock.requestPause();
      return;
    }
    if (e.key.toLowerCase() === 'v' && !e.metaKey && !e.ctrlKey && !e.altKey) {
      mock.variant = mock.variant === 'A' ? 'B' : 'A';
    }
  }
</script>

<svelte:window onkeydown={onKeydown} onblur={() => mock.stopJogOnBlur()} />

{#snippet setupPanel()}
  <div class="setup-actions">
    <button
      class="btn"
      type="button"
      disabled={mock.situation === 'running'}
      onclick={() => {
        mock.xyHomed = true;
        ui.toast('Référencement XY (IN2/IN3) simulé.');
      }}
    >
      <Home size={14} />{t('panels.btnHomeXY')}
    </button>
    <button
      class="btn"
      type="button"
      disabled={mock.situation === 'running'}
      onclick={() => {
        mock.xyOriginTrusted = true;
        ui.toast('Origine XY travail enregistrée (simulation).');
      }}
    >
      <Crosshair size={14} />{t('panels.btnZeroXY')}
    </button>
    <button
      class="btn"
      type="button"
      disabled={mock.situation === 'running'}
      onclick={() => {
        mock.zRefTrusted = true;
        ui.toast('Palpage Z platine 3,2 mm (martyr) simulé.');
      }}
    >
      <Target size={14} />{t('panels.btnProbeZ')}
    </button>
    {#if mock.situation === 'alarm'}
      <button
        class="btn primary"
        type="button"
        onclick={() => mock.setSituation('ready')}
      >
        <RotateCcw size={14} />{t('panels.btnResetAlarm')}
      </button>
    {/if}
  </div>
{/snippet}

{#snippet programMeta()}
  <dl class="kv">
    <dt>{t('panels.programFile')}</dt>
    <dd>tr9.sbp</dd>
    <dt>{t('panels.programSurface')}</dt>
    <dd class="accent">{t('panels.programSurfaceSpoilboard')}</dd>
    <dt>{t('panels.programSafeZ')}</dt>
    <dd class="tabular">24,00 mm</dd>
    <dt>{t('panels.programStock')}</dt>
    <dd class="tabular">18,00 mm</dd>
    <dt>{t('panels.programEvents')}</dt>
    <dd class="tabular">2 944 (72 arcs)</dd>
    <dt>{t('panels.programBounds')}</dt>
    <dd class="tabular">567 × 449 mm</dd>
  </dl>
{/snippet}

{#snippet expertBlock()}
  <dl class="kv mono">
    <dt>{t('panels.expertCom6')}</dt>
    <dd>CP210x 10C4:83C4</dd>
    <dt>{t('panels.expertCom7')}</dt>
    <dd>{mock.spindleRunning ? 'RUN 14000' : 'IDLE'}</dd>
    <dt>{t('panels.expertInputs')}</dt>
    <dd>{mock.situation === 'alarm' ? 'IN4=OPEN' : 'IN1=0 IN2=1 IN3=1 IN4=1'}</dd>
    <dt>{t('panels.expertJournal')}</dt>
    <dd>E001890 · L1942</dd>
  </dl>
{/snippet}

<div class="app">
  <AppBar />

  <!-- Bandeau simulation M7B : clairement distingué du poste réel -->
  <div class="sim-bar">
    <span class="sim-badge" use:tip={t('mockup.compareTip')}>
      <FlaskConical size={12} />
      {t('mockup.badge')}
    </span>

    <div class="sim-group" role="radiogroup" aria-label={t('mockup.variantLabel')}>
      <button
        type="button"
        role="radio"
        aria-checked={mock.variant === 'A'}
        class:on={mock.variant === 'A'}
        onclick={() => (mock.variant = 'A')}
      >
        {t('mockup.variantA')}
      </button>
      <button
        type="button"
        role="radio"
        aria-checked={mock.variant === 'B'}
        class:on={mock.variant === 'B'}
        onclick={() => (mock.variant = 'B')}
      >
        {t('mockup.variantB')}
      </button>
    </div>

    <div class="sim-group" role="radiogroup" aria-label={t('mockup.stateLabel')}>
      {#each situations as s (s)}
        <button
          type="button"
          role="radio"
          aria-checked={mock.situation === s}
          class:on={mock.situation === s}
          onclick={() => mock.setSituation(s)}
        >
          {t(`mockup.states.${s}`)}
        </button>
      {/each}
    </div>

    <div class="sim-group right-group" role="radiogroup" aria-label={t('mockup.telemetryLabel')}>
      <button
        type="button"
        role="radio"
        aria-checked={mock.telemetryMode === 'estimated'}
        class:on={mock.telemetryMode === 'estimated'}
        onclick={() => (mock.telemetryMode = 'estimated')}
      >
        {t('mockup.telemetryEstimated')}
      </button>
      <button
        type="button"
        role="radio"
        aria-checked={mock.telemetryMode === 'measured'}
        class:on={mock.telemetryMode === 'measured'}
        onclick={() => (mock.telemetryMode = 'measured')}
      >
        {t('mockup.telemetryMeasured')}
      </button>
    </div>
  </div>

  {#if mock.variant === 'A'}
    <!-- VARIANTE A : Cockpit Atelier 3 colonnes (Fab classique) -->
    <div class="main variant-a">
      <aside class="panel left">
        <Section id="a.prog" title={t('panels.secProgram')} step={1}>
          {@render programMeta()}
        </Section>
        <Section id="a.setup" title={t('panels.secSetup')} step={2}>
          {@render setupPanel()}
        </Section>
        <Section id="a.jog" title={t('panels.secJog')} step={3}>
          <JogPad />
        </Section>
      </aside>

      <main class="workspace">
        <ToolpathCanvas />
        <ProgressFooter />
      </main>

      <aside class="panel right">
        <div class="pinned-safety">
          <div class="sec-kicker">{t('panels.secControl')}</div>
          <SafetyCluster layout="stacked" />
        </div>
        <div class="right-scroll">
          <Section id="a.coords" title={t('panels.secCoords')}>
            <CoordinatesReadout layout="stacked" />
          </Section>
          <Section id="a.trust" title={t('panels.secTrust')}>
            <TrustStrip />
          </Section>
          <Section id="a.alerts" title={t('panels.secMessages')}>
            <Alerts alerts={activeAlerts} />
            {#if mock.expertMode}
              <div class="expert-box">
                <div class="sec-kicker">{t('panels.expertHeader')}</div>
                {@render expertBlock()}
              </div>
            {/if}
          </Section>
        </div>
      </aside>
    </div>
  {:else}
    <!-- VARIANTE B : Pupitre Panoramique + Bandeau fixe d'état & sécurité -->
    <div class="variant-b">
      <div class="b-ribbon">
        <CoordinatesReadout layout="ribbon" />
        <div class="b-ribbon-trust">
          <TrustStrip compact={true} />
        </div>
        <div class="b-ribbon-safety">
          <SafetyCluster layout="inline" />
        </div>
      </div>

      <div class="main variant-b-body">
        <aside class="panel left">
          <div class="b-tabs" role="tablist" aria-label={t('panels.secSetup')}>
            <button
              type="button"
              role="tab"
              aria-selected={mock.variantBTab === 'prepare'}
              class:on={mock.variantBTab === 'prepare'}
              onclick={() => (mock.variantBTab = 'prepare')}
            >
              {t('panels.tabPrepare')}
            </button>
            <button
              type="button"
              role="tab"
              aria-selected={mock.variantBTab === 'jog'}
              class:on={mock.variantBTab === 'jog'}
              onclick={() => (mock.variantBTab = 'jog')}
            >
              {t('panels.tabJog')}
            </button>
            <button
              type="button"
              role="tab"
              aria-selected={mock.variantBTab === 'diag'}
              class:on={mock.variantBTab === 'diag'}
              onclick={() => (mock.variantBTab = 'diag')}
            >
              {t('panels.tabDiag')}
            </button>
          </div>

          <div class="b-tab-content">
            {#if mock.variantBTab === 'prepare'}
              <Section id="b.prog" title={t('panels.secProgram')} step={1}>
                {@render programMeta()}
              </Section>
              <Section id="b.setup" title={t('panels.secSetup')} step={2}>
                {@render setupPanel()}
              </Section>
              <Section id="b.alerts" title={t('panels.secMessages')}>
                <Alerts alerts={activeAlerts} />
              </Section>
            {:else if mock.variantBTab === 'jog'}
              <Section id="b.jog" title={t('panels.secJog')}>
                <JogPad />
              </Section>
              <Section id="b.setup2" title={t('panels.secSetup')}>
                {@render setupPanel()}
              </Section>
            {:else}
              <Section id="b.exp" title={t('panels.expertHeader')}>
                {@render expertBlock()}
              </Section>
              <Section id="b.alerts2" title={t('panels.secMessages')}>
                <Alerts alerts={activeAlerts} />
              </Section>
            {/if}
          </div>
        </aside>

        <main class="workspace">
          <ToolpathCanvas />
          <ProgressFooter />
        </main>
      </div>
    </div>
  {/if}

  <StatusBar state={mock.situation === 'alarm' ? 'failed' : 'ready'} version="fabsbp-sbp-0.2">
    <span class="sep"></span>
    <span>{t('status.authority')}</span>
    {#snippet right()}
      <span>{t('status.profile')}</span>
    {/snippet}
  </StatusBar>
</div>

{#if ui.help}
  <Dialog title={t('help.title')} onclose={() => (ui.help = false)}>
    <h3>{t('help.shortcuts')}</h3>
    <dl class="keys">
      <dt><kbd>?</kbd></dt>
      <dd>{t('help.keys.help')}</dd>
      <dt><kbd>Espace</kbd></dt>
      <dd>{t('help.keys.pause')}</dd>
      <dt><kbd>V</kbd></dt>
      <dd>{t('help.keys.variant')}</dd>
    </dl>
  </Dialog>
{/if}

<div class="toasts" aria-live="polite">
  {#each ui.toasts as toast (toast.id)}
    <div class="toast">{toast.text}</div>
  {/each}
</div>

<style>
  .app {
    display: grid;
    grid-template-rows: auto auto 1fr auto;
    height: 100vh;
    min-width: 0;
  }

  /* Bandeau simulation M7B */
  .sim-bar {
    display: flex;
    align-items: center;
    gap: var(--s3);
    padding: 4px var(--s3);
    background: var(--bg-panel);
    border-bottom: 1px solid var(--border);
    flex-wrap: wrap;
  }

  .sim-badge {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 2px 8px;
    border-radius: var(--radius);
    background: var(--warning-tint);
    border: 1px solid var(--warning-border);
    color: var(--warning);
    font-size: var(--fs-xs);
    font-weight: 700;
    letter-spacing: 0.03em;
  }

  .sim-group {
    display: flex;
    padding: 2px;
    gap: 2px;
    background: var(--segment-track);
    border: 1px solid var(--border);
    border-radius: var(--radius);
  }

  .sim-group button {
    border: 0;
    border-radius: 3px;
    background: none;
    color: var(--text-muted);
    font-size: var(--fs-xs);
    padding: 3px 8px;
    font-weight: 500;
  }

  .sim-group button.on {
    background: var(--bg-elevated);
    color: var(--text-primary);
    box-shadow: inset 0 0 0 1px var(--border-strong);
  }

  .right-group {
    margin-left: auto;
  }

  /* Variante A : 3 colonnes */
  .main.variant-a {
    display: grid;
    grid-template-columns: 296px minmax(0, 1fr) 316px;
    min-height: 0;
  }

  /* Variante B : bandeau supérieur + 2 colonnes panoramiques */
  .variant-b {
    display: grid;
    grid-template-rows: auto 1fr;
    min-height: 0;
  }

  .b-ribbon {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--s3);
    padding: var(--s2) var(--s3);
    background: var(--bg-panel);
    border-bottom: 1px solid var(--border);
    flex-wrap: wrap;
  }

  .b-ribbon-trust {
    display: flex;
    align-items: center;
  }

  .b-ribbon-safety {
    margin-left: auto;
  }

  .main.variant-b-body {
    display: grid;
    grid-template-columns: 304px minmax(0, 1fr);
    min-height: 0;
  }

  .panel {
    background: var(--bg-panel);
    min-height: 0;
    display: flex;
    flex-direction: column;
  }

  .panel.left {
    border-right: 1px solid var(--border);
    overflow-y: auto;
  }

  .panel.right {
    border-left: 1px solid var(--border);
    overflow: hidden;
  }

  .pinned-safety {
    padding: var(--s3);
    border-bottom: 1px solid var(--border);
    background: var(--bg-chrome);
    flex: none;
  }

  .right-scroll {
    flex: 1;
    overflow-y: auto;
    min-height: 0;
  }

  .sec-kicker {
    font-size: var(--fs-xs);
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--text-section);
    margin-bottom: var(--s2);
  }

  .workspace {
    display: grid;
    grid-template-rows: 1fr auto;
    gap: var(--s2);
    padding: var(--s3);
    background: var(--bg-workspace);
    min-width: 0;
    min-height: 0;
  }

  .b-tabs {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 2px;
    padding: var(--s2);
    border-bottom: 1px solid var(--border);
    background: var(--bg-chrome);
  }

  .b-tabs button {
    height: var(--control-h);
    border: 1px solid transparent;
    border-radius: var(--radius);
    background: none;
    color: var(--text-secondary);
    font-size: var(--fs-sm);
    font-weight: 500;
  }

  .b-tabs button.on {
    background: var(--bg-elevated);
    border-color: var(--border-strong);
    color: var(--text-primary);
  }

  .b-tab-content {
    flex: 1;
    overflow-y: auto;
    min-height: 0;
  }

  .setup-actions {
    display: grid;
    gap: 6px;
  }

  .kv {
    display: grid;
    grid-template-columns: 1fr auto;
    gap: 5px var(--s2);
    margin: 0;
    font-size: var(--fs-sm);
  }

  .kv dt {
    color: var(--text-secondary);
  }

  .kv dd {
    margin: 0;
    text-align: right;
    color: var(--text-primary);
    font-weight: 500;
  }

  .kv dd.accent {
    color: var(--info);
  }

  .kv.mono dd {
    font-family: var(--mono);
    font-size: var(--fs-xs);
  }

  .expert-box {
    margin-top: var(--s3);
    padding-top: var(--s2);
    border-top: 1px solid var(--divider);
  }

  .keys {
    display: grid;
    grid-template-columns: 96px 1fr;
    gap: 6px var(--s3);
    margin: 0;
  }

  .keys dd {
    margin: 0;
  }

  kbd {
    display: inline-block;
    padding: 1px 6px;
    border: 1px solid var(--border-strong);
    border-radius: var(--radius);
    background: var(--bg-control);
    font: 500 var(--fs-sm) var(--font);
    color: var(--text-primary);
  }

  .toasts {
    position: fixed;
    bottom: 36px;
    left: 50%;
    transform: translateX(-50%);
    display: flex;
    flex-direction: column;
    gap: 6px;
    z-index: 900;
    pointer-events: none;
  }

  .toast {
    padding: 8px 14px;
    border-radius: var(--radius-lg);
    background: var(--tooltip-bg);
    color: var(--tooltip-text);
    font-size: var(--fs-sm);
    box-shadow: var(--shadow-pop);
  }
</style>
