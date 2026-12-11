<script lang="ts">
  // Barre d'application FabSBP : liseré d'identité #38BDF8 (2 px), logo portique,
  // sélecteur rapide de fichier .sbp réel (tr9 / contour-1 / trophee),
  // bascule Guidé / Expert, unités, langue, thème et aide.
  import {
    ChevronDown,
    CircleHelp,
    FileCode2,
    FolderOpen,
    Monitor,
    Moon,
    Plug,
    PlugZap,
    Search,
    SlidersHorizontal,
    Smartphone,
    Sun,
    Unplug,
  } from '@lucide/svelte';
  import Popover from './Popover.svelte';
  import { theme, THEMES } from '../lib/theme.svelte';
  import { ui } from '../lib/ui.svelte';
  import { tip } from '../lib/tip';
  import { i18n, LOCALES, t } from '../lib/i18n.svelte';
  import { APP_NAME } from '../lib/app';
  import { daemon } from '../lib/daemonClient.svelte';
  import { mock, WORKSHOP_JOBS } from '../lib/mockMachine.svelte';

  let {
    onOpenPalette,
    onOpenRemote,
  }: {
    onOpenPalette?: () => void;
    onOpenRemote?: () => void;
  } = $props();
</script>

<header class="bar">
  <div class="brand">
    <img class="logo" src="/logo.svg" alt="" width="24" height="24" />
    <span class="name">{APP_NAME}</span>
    <span class="tag">{t('app.tagline')}</span>
  </div>

  <Popover label={t('file.menu')} width={280}>
    {#snippet trigger({ open, toggle })}
      <button
        class="file-chip"
        class:open
        type="button"
        disabled={mock.situation === 'running' || mock.situation === 'paused'}
        aria-haspopup="menu"
        aria-expanded={open}
        use:tip={mock.situation === 'running' || mock.situation === 'paused'
          ? 'Fichier verrouillé pendant le job actif ou en pause'
          : t('file.nameHint')}
        onclick={toggle}
      >
        <FileCode2 size={14} />
        <span class="fname">{mock.loadedJob ? mock.loadedJob.name : t('file.untitled')}</span>
        {#if mock.loadedJob}
          <span class="fmeta tabular">
            {mock.loadedJob.declaredZSurface === 'spoilboard' ? t('trust.zSurfaceSpoilboard') : t('trust.zSurfaceStock')}
          </span>
        {/if}
        <ChevronDown size={13} />
      </button>
    {/snippet}
    {#snippet content({ close })}
      {#each WORKSHOP_JOBS as job (job.id)}
        <button
          class="row"
          type="button"
          onclick={() => {
            mock.loadJob(job);
            close();
          }}
        >
          <FolderOpen size={14} />
          <span class="rname">{job.name}</span>
          <span class="rmeta tabular">
            {job.sizeXMm}×{job.sizeYMm} · {job.declaredZSurface === 'spoilboard' ? 'Plateau' : 'Brut'}
          </span>
        </button>
      {/each}
      <div class="divider"></div>
      <button
        class="row"
        type="button"
        onclick={() => {
          mock.selectScenario('empty');
          close();
        }}
      >
        <span class="rname">{t('file.new')}</span>
      </button>
    {/snippet}
  </Popover>

  {#if mock.expertMode}
    <button
      class="file-chip prof-btn"
      class:open={mock.scenario === 'profile'}
      type="button"
      use:tip={`Profil actif : ${mock.activeProfileName} (rév. ${mock.activeProfileRevision}, ${mock.activeProfilePlaceholderCount} provisoire(s))`}
      onclick={() => mock.selectScenario(mock.scenario === 'profile' ? (mock.loadedJob ? 'setup' : 'empty') : 'profile')}
    >
      <SlidersHorizontal size={13} />
      <span class="fname">{mock.activeProfileId}</span>
      <span class="fmeta tabular">rév. {mock.activeProfileRevision}</span>
      {#if mock.activeProfilePlaceholderCount > 0}
        <span class="ph-badge tabular">{mock.activeProfilePlaceholderCount} prov.</span>
      {/if}
    </button>
  {/if}

  <div class="right">
    <button
      class="file-chip cmd-chip"
      type="button"
      aria-label={t('palette.buttonLabel')}
      use:tip={t('palette.buttonLabel')}
      onclick={() => onOpenPalette?.()}
    >
      <Search size={13} />
      <kbd class="cmd-kbd">⌘K</kbd>
    </button>

    <button
      class="file-chip remote-chip"
      class:remote-on={mock.remoteSession.active}
      class:remote-mobile={mock.remoteSession.active_controller === 'mobile'}
      type="button"
      aria-label={t('remote.buttonLabel')}
      use:tip={t('remote.buttonLabel')}
      onclick={() => onOpenRemote?.()}
    >
      <Smartphone size={13} />
      {#if mock.remoteSession.active}
        <span class="fname">
          {mock.remoteSession.connected_client ? t('remote.activeBadge') : 'Wi-Fi'}
        </span>
      {/if}
    </button>

    {#if daemon.isTauri}
      <Popover label="Connexion ShopBot V2xx (LEVEL 5 / 6)" width={320}>
        {#snippet trigger({ open, toggle })}
          <button
            class="live-chip"
            class:connected={mock.liveMode}
            class:level6={mock.liveMode && mock.liveDryRunUnlocked && !mock.liveSpindleUnlocked}
            class:level7={mock.liveMode && mock.liveSpindleUnlocked}
            class:detected={!mock.liveMode && daemon.v2xxOnline}
            class:open
            type="button"
            aria-haspopup="dialog"
            aria-expanded={open}
            onclick={toggle}
            use:tip={mock.liveMode
              ? mock.liveSpindleUnlocked
                ? 'ShopBot V2xx connectée en direct (LEVEL 7 — broche HSD & sorties autorisées sous supervision, M15)'
                : mock.liveDryRunUnlocked
                  ? 'ShopBot V2xx connectée en direct (LEVEL 6 — exécution .sbp à vide, OUT = 0x00)'
                  : 'ShopBot V2xx connectée en direct (LEVEL 5 — mouvements manuels uniquement, OUT = 0x00)'
              : daemon.v2xxOnline
                ? 'ShopBot V2xx détectée sur USB — cliquer pour connecter en mode manuel (LEVEL 5)'
                : 'Mode Simulation (aucun contrôleur V2xx détecté sur USB)'}
          >
            {#if mock.liveMode}
              <PlugZap size={13} />
              <span>
                {mock.liveSpindleUnlocked
                  ? 'V2xx LIVE · L7'
                  : mock.liveDryRunUnlocked
                    ? 'V2xx LIVE · L6'
                    : 'V2xx LIVE · L5'}
              </span>
            {:else}
              <Plug size={13} />
              <span>{daemon.v2xxOnline ? 'V2xx USB prêt' : 'Simulation'}</span>
            {/if}
            <ChevronDown size={12} />
          </button>
        {/snippet}
        {#snippet content({ close })}
          <div class="live-pop">
            {#if mock.liveMode}
              <p class="live-title">
                {mock.liveSpindleUnlocked
                  ? 'ShopBot V2xx active — LEVEL 7 (Broche & sorties · M15)'
                  : mock.liveDryRunUnlocked
                    ? 'ShopBot V2xx active — LEVEL 6 (À vide)'
                    : 'ShopBot V2xx active — LEVEL 5 (Manuel)'}
              </p>
              <p class="live-desc">
                {#if mock.liveSpindleUnlocked}
                  <strong>Broche HSD (OUT1/OUT4 + COM7)</strong> et sorties qualifiées déverrouillées
                  sous supervision (<strong>sans fraise</strong> en M15). Reverrouiller interdit toute nouvelle activation et demande la coupure <code>OUT = 0x00</code> (vérifiée par ST50).
                {:else if mock.liveDryRunUnlocked}
                  Exécution automatique <code>.sbp</code> à vide active : <strong>broche OFF</strong>,
                  <strong>sans fraise</strong>, Z0 haut en l’air. Sorties <code>0xF0</code> inhibées
                  (<code>OUT = 0x00</code>{mock.liveInhibitedOutputs > 0 ? `, ${mock.liveInhibitedOutputs} inhibée(s)` : ''}).
                {:else}
                  Mouvements manuels bornés, référencement XY, palpage Z et GoTo actifs.
                  Sorties verrouillées à <code>OUT = 0x00</code>.
                {/if}
              </p>
              <button
                class="btn"
                class:primary={!mock.liveDryRunUnlocked}
                type="button"
                disabled={mock.situation === 'running' || mock.situation === 'paused'}
                onclick={() => {
                  void mock.setLiveDryRunUnlocked(!mock.liveDryRunUnlocked);
                  close();
                }}
              >
                <PlugZap size={13} />
                {mock.liveDryRunUnlocked
                  ? 'Revenir en Manuel seul (LEVEL 5)'
                  : 'Déverrouiller Exécution à vide (LEVEL 6)'}
              </button>
              <button
                class="btn"
                class:warn-btn={!mock.liveSpindleUnlocked}
                type="button"
                disabled={mock.situation === 'running' || mock.situation === 'paused'}
                onclick={() => {
                  void mock.setLiveSpindleUnlocked(!mock.liveSpindleUnlocked);
                  close();
                }}
              >
                <PlugZap size={13} />
                {mock.liveSpindleUnlocked
                  ? 'Reverrouiller Broche (L7 → L6, OUT=0x00)'
                  : 'Déverrouiller Broche & Sorties (LEVEL 7 · M15)'}
              </button>
              <button
                class="btn danger"
                type="button"
                onclick={() => {
                  void mock.disconnectLive();
                  close();
                }}
              >
                <Unplug size={13} />
                Déconnecter V2xx (retour Simulation)
              </button>
            {:else}
              <p class="live-title">Passer sur la ShopBot V2xx (LEVEL 5)</p>
              <p class="live-desc">
                Vérifier avant connexion : <strong>clé broche OFF</strong>, <strong>aucune fraise</strong>,
                zone dégagée et <strong>Stop rouge à portée</strong>. Sorties verrouillées à <code>0x00</code>.
              </p>
              <button
                class="btn primary"
                type="button"
                disabled={!daemon.v2xxOnline}
                onclick={() => {
                  void mock.connectLiveManual();
                  close();
                }}
              >
                <PlugZap size={13} />
                {daemon.v2xxOnline ? 'Connecter la ShopBot (LEVEL 5)' : 'ShopBot V2xx non détectée'}
              </button>
            {/if}
          </div>
        {/snippet}
      </Popover>
    {/if}

    <div class="units" role="radiogroup" aria-label={t('app.modeLabel')}>
      <button
        type="button"
        role="radio"
        aria-checked={!mock.expertMode}
        class:on={!mock.expertMode}
        onclick={() => mock.setExpertMode(false)}
      >
        {t('app.modeGuided')}
      </button>
      <button
        type="button"
        role="radio"
        aria-checked={mock.expertMode}
        class:on={mock.expertMode}
        onclick={() => mock.setExpertMode(true)}
      >
        {t('app.modeExpert')}
      </button>
    </div>

    <div class="units" role="radiogroup" aria-label={t('app.units')}>
      {#each [['mm', 'mm'], ['in', t('app.inches')]] as [id, label] (id)}
        <button
          type="button"
          role="radio"
          aria-checked={ui.units === id}
          class:on={ui.units === id}
          onclick={() => (ui.units = id as 'mm' | 'in')}
        >
          {label}
        </button>
      {/each}
    </div>

    <div class="units" role="radiogroup" aria-label={t('app.language')}>
      {#each LOCALES as l (l.id)}
        <button
          type="button"
          role="radio"
          aria-checked={i18n.locale === l.id}
          aria-label={l.label}
          class:on={i18n.locale === l.id}
          onclick={() => i18n.set(l.id)}
        >
          {l.id.toUpperCase()}
        </button>
      {/each}
    </div>

    <div class="units theme" role="radiogroup" aria-label={t('app.theme')}>
      {#each THEMES as th (th)}
        {@const Icon = { system: Monitor, light: Sun, dark: Moon }[th]}
        <button
          type="button"
          role="radio"
          aria-checked={theme.choice === th}
          aria-label={t(`app.themes.${th}`)}
          class:on={theme.choice === th}
          use:tip={t(`app.themes.${th}`)}
          onclick={() => theme.set(th)}
        >
          <Icon size={12} />
        </button>
      {/each}
    </div>

    <button
      class="btn quiet icon"
      type="button"
      use:tip={`${t('app.help')} (?)`}
      aria-label={t('app.help')}
      onclick={() => (ui.help = true)}
    >
      <CircleHelp size={16} />
    </button>
  </div>
</header>

<style>
  .bar {
    position: relative;
    display: flex;
    align-items: center;
    gap: var(--s3);
    height: 42px;
    padding: 0 var(--s3);
    background: var(--bg-chrome);
    border-bottom: 1px solid var(--border);
  }

  .bar::before {
    content: '';
    position: absolute;
    inset: 0 0 auto 0;
    height: 2px;
    background: var(--identity);
    opacity: 0.9;
  }

  .brand {
    display: flex;
    align-items: center;
    gap: var(--s2);
  }

  .logo {
    width: 24px;
    height: 24px;
    display: block;
  }

  .name {
    font-weight: 700;
    font-size: var(--fs-lg);
    letter-spacing: -0.01em;
  }

  .tag {
    color: var(--text-muted);
    font-size: var(--fs-sm);
    white-space: nowrap;
  }

  @media (max-width: 1220px) {
    .tag {
      display: none;
    }
  }

  .file-chip {
    display: inline-flex;
    align-items: center;
    gap: var(--s2);
    height: var(--control-h);
    padding: 0 var(--s2);
    background: var(--bg-panel);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    color: var(--text-secondary);
    font-size: var(--fs-sm);
    white-space: nowrap;
  }

  .file-chip:hover,
  .file-chip.open {
    border-color: var(--border-strong);
    background: var(--bg-hover);
  }

  .fname {
    color: var(--text-primary);
    font-weight: 600;
  }

  .fmeta {
    color: var(--info);
    font-size: var(--fs-xs);
    padding-left: var(--s1);
    border-left: 1px solid var(--border);
  }

  .row {
    display: flex;
    align-items: center;
    gap: var(--s2);
    width: 100%;
    padding: 6px var(--s2);
    background: none;
    border: 0;
    border-radius: var(--radius);
    text-align: left;
    color: var(--text-secondary);
  }

  .row:hover {
    background: var(--bg-hover);
    color: var(--text-primary);
  }

  .rname {
    flex: 1;
    color: var(--text-primary);
    font-weight: 500;
  }

  .rmeta {
    font-size: var(--fs-xs);
    color: var(--text-muted);
  }

  .divider {
    height: 1px;
    margin: var(--s1) 0;
    background: var(--divider);
  }

  .right {
    margin-left: auto;
    display: flex;
    align-items: center;
    gap: var(--s2);
  }

  .units {
    display: flex;
    height: 24px;
    padding: 2px;
    gap: 2px;
    background: var(--segment-track);
    border: 1px solid var(--border);
    border-radius: var(--radius);
  }

  .units button {
    padding: 0 var(--s2);
    border: 0;
    border-radius: 3px;
    background: none;
    color: var(--text-muted);
    font-size: var(--fs-sm);
  }

  .units button.on {
    background: var(--bg-elevated);
    color: var(--text-primary);
    box-shadow: inset 0 0 0 1px var(--border);
  }

  .theme button {
    display: grid;
    place-items: center;
    padding: 0 6px;
  }

  .prof-btn {
    max-width: 240px;
  }

  .ph-badge {
    padding: 1px 5px;
    border-radius: 999px;
    background: var(--warning-tint);
    border: 1px solid var(--warning-border);
    color: var(--warning);
    font-size: 10px;
    font-weight: 600;
  }

  .live-chip {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 24px;
    padding: 0 10px;
    white-space: nowrap;
    flex-shrink: 0;
    border-radius: var(--radius);
    border: 1px solid var(--border);
    background: var(--bg-elevated);
    color: var(--text-secondary);
    font-size: var(--fs-sm);
    font-weight: 600;
    cursor: pointer;
  }

  .live-chip.detected {
    border-color: var(--accent);
    color: var(--accent);
  }

  .live-chip.connected {
    border-color: var(--warning);
    background: var(--warning-tint);
    color: var(--warning);
  }

  .live-chip.level6 {
    border-color: var(--info);
    background: var(--info-tint, rgba(56, 189, 248, 0.14));
    color: var(--info);
  }

  .live-chip.level7 {
    border-color: var(--warning-border);
    background: var(--warning-tint);
    color: var(--warning);
  }

  .warn-btn {
    border-color: var(--warning-border);
    color: var(--warning);
  }

  .live-pop {
    display: grid;
    gap: 8px;
    padding: 8px;
  }

  .live-title {
    margin: 0;
    font-size: var(--fs-sm);
    font-weight: 600;
    color: var(--text-primary);
  }

  .live-desc {
    margin: 0;
    font-size: var(--fs-xs);
    line-height: 1.4;
    color: var(--text-secondary);
  }

  .live-desc code {
    font-family: var(--font-mono);
    font-size: 11px;
  }

  .cmd-kbd {
    font-family: var(--font-mono);
    font-size: 10.5px;
    color: var(--text-muted);
    background: none;
    border: 0;
    padding: 0;
  }

  .remote-chip.remote-on {
    border-color: var(--info);
    color: var(--info);
  }

  .remote-chip.remote-mobile {
    border-color: var(--ok);
    color: var(--ok);
  }
</style>
