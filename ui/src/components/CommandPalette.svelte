<script lang="ts">
  // Palette clavier flottante `⌘K` / `Ctrl+K` (`R-028`).
  // Positionnée sous `AppBar` SANS `<dialog>.showModal()` ni backdrop bloquant afin que
  // les boutons critiques `Pause` et `Stop` (`[data-safety-control]`) restent directement
  // cliquables au premier clic à tout instant.
  import { tick } from 'svelte';
  import { Search, CornerDownLeft, AlertTriangle, Activity, Cpu, Download, Copy, Pause, ArrowUpRight, X } from '@lucide/svelte';
  import { i18n } from '../lib/i18n.svelte';
  import { panelPrefs, type CockpitPhase } from '../lib/panelPrefs.svelte';
  import {
    buildDiagnosticReportJson,
    type DiagnosticReport,
    type V2xxDiagnosticSnapshotDto,
  } from '../lib/diagnosticExport';
  import {
    queryCommandPalette,
    shouldIgnorePaletteEnterKey,
    type PaletteAlarmEntry,
    type PaletteCoordinatesSnapshot,
    type PaletteItem,
    type PalettePanelSectionId,
    type PalettePauseStatus,
    type PaletteRevealTarget,
    type PaletteSituation,
  } from '../lib/commandPaletteModel';

  let {
    open = false,
    expertMode = false,
    situation = 'prep',
    cockpitPhase = 'prep',
    units = 'mm',
    theme = 'dark',
    liveMode = false,
    controllerConnection = 'simulation',
    daemonLink = 'connected',
    authority = 'LEVEL 0',
    v2xxUsbPresent = null,
    spindleUsbPresent = null,
    coordinates = {
      units: 'mm',
      provenance: 'simulated',
      work: { x: 0, y: 0, z: 0 },
      machine: { x: 0, y: 0, z: 0 },
    },
    activeAlarms = [],
    canPause = false,
    pauseStatus = 'none',
    v2xxDiagnostics = null,
    onclose,
    onstopjog,
    onrevealpanel,
    onopenremotemodal,
    ontoggleunits,
    ontoggletheme,
    ontogglelocale,
    ontogglemode,
    oncopycoordinates,
    onrequestpause,
    onexportdiagnostics,
  }: {
    open?: boolean;
    expertMode?: boolean;
    situation?: PaletteSituation;
    cockpitPhase?: CockpitPhase;
    units?: 'mm' | 'in';
    theme?: 'dark' | 'light' | 'system';
    liveMode?: boolean;
    controllerConnection?: string;
    daemonLink?: string;
    authority?: string;
    v2xxUsbPresent?: boolean | null;
    spindleUsbPresent?: boolean | null;
    coordinates?: PaletteCoordinatesSnapshot;
    activeAlarms?: PaletteAlarmEntry[];
    canPause?: boolean;
    pauseStatus?: PalettePauseStatus;
    v2xxDiagnostics?: V2xxDiagnosticSnapshotDto | null;
    onclose: () => void;
    onstopjog?: () => void;
    onrevealpanel?: (sectionId: PalettePanelSectionId, revealTarget?: PaletteRevealTarget) => void;
    onopenremotemodal?: () => void;
    ontoggleunits?: (nextUnits: 'mm' | 'in') => void;
    ontoggletheme?: (nextTheme: 'dark' | 'light') => void;
    ontogglelocale?: (nextLocale: 'fr' | 'en') => void;
    ontogglemode?: (nextExpertMode: boolean) => void;
    oncopycoordinates?: (clipboardText: string) => void;
    onrequestpause?: () => void;
    onexportdiagnostics?: (payload: { report: DiagnosticReport; json: string }) => void;
  } = $props();

  let panelEl = $state<HTMLDivElement>();
  let inputEl = $state<HTMLInputElement>();
  let query = $state('');
  let selectedIndex = $state(0);
  let feedbackMsg = $state<string | null>(null);
  let nowTickMs = $state(Date.now());

  let previousFocusEl: HTMLElement | null = null;
  let wasOpen = false;
  let feedbackTimer: ReturnType<typeof setTimeout> | null = null;

  const isFr = $derived(i18n.locale === 'fr');

  const filteredItems = $derived(
    queryCommandPalette(
      {
        locale: i18n.locale,
        expertMode,
        situation,
        units,
        theme,
        liveMode,
        controllerConnection,
        daemonLink,
        authority,
        v2xxUsbPresent,
        spindleUsbPresent,
        coordinates,
        activeAlarms,
        canPause,
        pauseStatus,
        v2xxDiagnostics,
        nowEpochMs: nowTickMs,
      },
      query,
    ),
  );

  const safeIndex = $derived(
    filteredItems.length === 0
      ? -1
      : Math.min(Math.max(0, selectedIndex), filteredItems.length - 1),
  );

  const selectedItem = $derived<PaletteItem | null>(
    safeIndex >= 0 ? (filteredItems[safeIndex] ?? null) : null,
  );

  function showFeedback(message: string) {
    feedbackMsg = message;
    if (feedbackTimer !== null) {
      clearTimeout(feedbackTimer);
    }
    feedbackTimer = setTimeout(() => {
      feedbackMsg = null;
      feedbackTimer = null;
    }, 2400);
  }

  function closePalette(options: { restoreFocus: boolean }) {
    const toFocus = options.restoreFocus ? previousFocusEl : null;
    previousFocusEl = null;
    onclose();
    if (toFocus && typeof toFocus.focus === 'function') {
      queueMicrotask(() => {
        if (toFocus.isConnected) {
          toFocus.focus();
        }
      });
    }
  }

  function suppressHeldEnterUntilKeyup() {
    if (typeof window === 'undefined') return;
    let cleaned = false;
    const cleanup = () => {
      if (cleaned) return;
      cleaned = true;
      window.removeEventListener('keydown', onKeyDown, true);
      window.removeEventListener('keypress', onKeyPress, true);
      window.removeEventListener('keyup', onKeyUp, true);
      window.removeEventListener('blur', cleanup, true);
    };
    const onKeyDown = (ev: KeyboardEvent) => {
      if (ev.key === 'Enter') {
        if (ev.repeat) {
          ev.preventDefault();
          ev.stopImmediatePropagation();
        } else {
          // Fresh press after release: lift guard immediately.
          cleanup();
        }
      }
    };
    const onKeyPress = (ev: KeyboardEvent) => {
      if (ev.key === 'Enter') {
        ev.preventDefault();
        ev.stopImmediatePropagation();
      }
    };
    const onKeyUp = (ev: KeyboardEvent) => {
      if (ev.key === 'Enter') {
        ev.preventDefault();
        ev.stopImmediatePropagation();
        cleanup();
      }
    };
    window.addEventListener('keydown', onKeyDown, true);
    window.addEventListener('keypress', onKeyPress, true);
    window.addEventListener('keyup', onKeyUp, true);
    window.addEventListener('blur', cleanup, true);
    setTimeout(cleanup, 2000);
  }

  function focusRevealedSection(sectionId: PalettePanelSectionId, revealTarget?: PaletteRevealTarget) {
    if (typeof document === 'undefined') return;
    requestAnimationFrame(() => {
      const selectorCandidates = [
        revealTarget ? `[data-reveal-target="${revealTarget}"]` : null,
        `[data-section-id="${sectionId}"]`,
        `#${CSS.escape(sectionId)}`,
      ].filter((v): v is string => Boolean(v));

      for (const sel of selectorCandidates) {
        const container = document.querySelector<HTMLElement>(sel);
        if (!container) continue;
        container.scrollIntoView({ block: 'nearest', behavior: 'smooth' });
        // Focus a non-activating title/container (`tabindex="-1"`) rather than an actionable
        // `<button>` so holding or releasing `Enter` can NEVER trigger homing, zeroing, or outputs (`R-028`).
        const heading =
          container.querySelector<HTMLElement>('.title, h2, h3, [data-reveal-heading]') ?? container;
        if (!heading.hasAttribute('tabindex')) {
          heading.setAttribute('tabindex', '-1');
        }
        heading.focus({ preventScroll: true });
        return;
      }
    });
  }

  function triggerDiagnosticDownload() {
    const { report, json } = buildDiagnosticReportJson({
      liveMode,
      nowEpochMs: Date.now(),
      connection: {
        controller: controllerConnection,
        daemonLink,
        v2xxUsbPresent,
        spindleUsbPresent,
      },
      authority,
      coordinates: {
        units: coordinates.units,
        provenance: coordinates.provenance,
        work: coordinates.work,
        machine: coordinates.machine,
      },
      activeAlarms: activeAlarms.map((a) => ({
        id: a.id ?? null,
        code: a.code ?? null,
        title: a.title,
        reason: a.reason,
        severity: a.severity ?? 'alarm',
      })),
      v2xx: v2xxDiagnostics,
    });

    onexportdiagnostics?.({ report, json });

    if (typeof document !== 'undefined' && typeof URL !== 'undefined') {
      const stamp = report.exported_at_iso.replace(/[:.]/g, '-');
      const blob = new Blob([json], { type: 'application/json;charset=utf-8' });
      const url = URL.createObjectURL(blob);
      const anchor = document.createElement('a');
      anchor.href = url;
      anchor.download = `fabsbp-diagnostic-${stamp}.json`;
      document.body.appendChild(anchor);
      anchor.click();
      anchor.remove();
      setTimeout(() => URL.revokeObjectURL(url), 1000);
    }

    showFeedback(isFr ? 'Rapport JSON local exporté' : 'Local JSON report exported');
  }

  async function copyTextSafe(text: string) {
    try {
      await navigator.clipboard.writeText(text);
    } catch {
      showFeedback(isFr ? 'Copie impossible. Sélectionnez les coordonnées dans l’aperçu.' : 'Copy failed. Select the coordinates in the preview.');
      return;
    }
    oncopycoordinates?.(text);
    showFeedback(isFr ? 'Coordonnées copiées' : 'Coordinates copied');
  }

  function activateItem(item: PaletteItem | null) {
    if (!item || item.disabled) return;
    const act = item.action;

    switch (act.kind) {
      case 'reveal_panel': {
        suppressHeldEnterUntilKeyup();
        panelPrefs.reveal(act.sectionId, cockpitPhase, expertMode, act.revealTarget);
        onrevealpanel?.(act.sectionId, act.revealTarget);
        closePalette({ restoreFocus: false });
        focusRevealedSection(act.sectionId, act.revealTarget);
        return;
      }
      case 'open_remote_modal': {
        suppressHeldEnterUntilKeyup();
        closePalette({ restoreFocus: false });
        onopenremotemodal?.();
        return;
      }
      case 'inspect_only': {
        // Garde la palette ouverte pour lire le volet de détail.
        return;
      }
      case 'toggle_units': {
        ontoggleunits?.(act.nextUnits);
        showFeedback(
          isFr ? `Unités : ${act.nextUnits}` : `Display units: ${act.nextUnits}`,
        );
        return;
      }
      case 'toggle_theme': {
        ontoggletheme?.(act.nextTheme);
        showFeedback(
          isFr
            ? `Thème : ${act.nextTheme === 'dark' ? 'Sombre' : 'Clair'}`
            : `Theme: ${act.nextTheme === 'dark' ? 'Dark' : 'Light'}`,
        );
        return;
      }
      case 'toggle_locale': {
        i18n.set(act.nextLocale);
        ontogglelocale?.(act.nextLocale);
        return;
      }
      case 'toggle_mode': {
        ontogglemode?.(act.nextExpertMode);
        showFeedback(
          isFr
            ? `Mode : ${act.nextExpertMode ? 'Expert' : 'Guidé'}`
            : `Mode: ${act.nextExpertMode ? 'Expert' : 'Guided'}`,
        );
        return;
      }
      case 'copy_coordinates': {
        void copyTextSafe(act.clipboardText);
        return;
      }
      case 'export_diagnostics': {
        triggerDiagnosticDownload();
        return;
      }
      case 'pause_job': {
        onrequestpause?.();
        showFeedback(isFr ? 'Demande de pause transmise' : 'Pause request sent');
        return;
      }
    }
  }

  function handleInputKeydown(e: KeyboardEvent) {
    // Neutralise inconditionnellement tout raccourci clavier du poste (jog flèches, Espace, etc.).
    e.stopPropagation();

    if (e.key === 'Escape') {
      e.preventDefault();
      closePalette({ restoreFocus: true });
      return;
    }

    if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 'k') {
      e.preventDefault();
      closePalette({ restoreFocus: true });
      return;
    }

    if (e.key === 'ArrowDown') {
      e.preventDefault();
      if (filteredItems.length > 0) {
        selectedIndex = (safeIndex + 1) % filteredItems.length;
      }
      return;
    }

    if (e.key === 'ArrowUp') {
      e.preventDefault();
      if (filteredItems.length > 0) {
        selectedIndex = (safeIndex - 1 + filteredItems.length) % filteredItems.length;
      }
      return;
    }

    if (e.key === 'Enter') {
      e.preventDefault();
      if (shouldIgnorePaletteEnterKey(e)) {
        return;
      }
      activateItem(selectedItem);
    }
  }

  function handleInputKeyup(e: KeyboardEvent) {
    e.stopPropagation();
  }

  // Cycle d'ouverture / fermeture : arrêt immédiat de tout jog maintenu et focus sur la recherche.
  $effect(() => {
    if (open && !wasOpen) {
      wasOpen = true;
      onstopjog?.();
      previousFocusEl =
        typeof document !== 'undefined' && document.activeElement instanceof HTMLElement
          ? document.activeElement
          : null;
      query = '';
      selectedIndex = 0;
      feedbackMsg = null;
      nowTickMs = Date.now();
      void tick().then(() => {
        inputEl?.focus();
      });
    } else if (!open && wasOpen) {
      wasOpen = false;
    }
  });

  // Rafraîchit l'âge des trames ST50/COM7/tampon pendant l'ouverture sans aucun appel USB.
  $effect(() => {
    if (!open) return;
    const timer = setInterval(() => {
      nowTickMs = Date.now();
    }, 1000);
    return () => clearInterval(timer);
  });

  // Clic extérieur : ferme la palette SAUF si la cible est un bouton `[data-safety-control]`
  // afin que `Pause` et `Stop` s'exécutent directement dès le premier clic.
  $effect(() => {
    if (!open || typeof window === 'undefined') return;

    const handleOutsidePointerDown = (e: PointerEvent) => {
      const target = e.target instanceof Element ? e.target : null;
      if (!target) return;
      if (panelEl?.contains(target)) return;
      if (target.closest('[data-safety-control]')) {
        // Ne pas intercepter ni détourner le clic de sécurité Pause / Stop !
        return;
      }
      closePalette({ restoreFocus: false });
    };

    window.addEventListener('pointerdown', handleOutsidePointerDown, true);
    return () => {
      window.removeEventListener('pointerdown', handleOutsidePointerDown, true);
    };
  });

  function formatHexByte(value: number | null): string {
    if (value === null || !Number.isFinite(value)) return '—';
    return `0x${value.toString(16).toUpperCase().padStart(2, '0')} (${value})`;
  }

  function formatAgeBadge(available: boolean, ageMs: number | null, stale: boolean): string {
    if (!available) return isFr ? 'Non collectée' : 'Not collected';
    if (ageMs === null) return isFr ? 'Âge inconnu' : 'Age unknown';
    const text = ageMs < 1000 ? `${ageMs} ms` : `${(ageMs / 1000).toFixed(1)} s`;
    if (stale) return isFr ? `Périmée · ${text}` : `Stale · ${text}`;
    return text;
  }
</script>

{#if open}
  <div
    class="palette-shell"
    bind:this={panelEl}
    role="region"
    aria-label={isFr ? 'Palette de commandes et diagnostic' : 'Command and diagnostic palette'}
  >
    <div class="search-bar">
      <Search size={15} />
      <input
        bind:this={inputEl}
        class="search-input"
        type="text"
        value={query}
        oninput={(e) => {
          query = (e.currentTarget as HTMLInputElement).value;
          selectedIndex = 0;
        }}
        onkeydown={handleInputKeydown}
        onkeyup={handleInputKeyup}
        placeholder={isFr
          ? 'Rechercher un panneau, une alarme, Z0 / palper, ST50, COM7… (FR / EN)'
          : 'Search panel, alarm, Z0 / probe, ST50, COM7… (FR / EN)'}
        aria-label={isFr ? 'Rechercher dans la palette' : 'Search command palette'}
        autocomplete="off"
        spellcheck="false"
      />
      {#if situation === 'running'}
        <span class="mode-pill running-pill">
          {isFr ? 'Programme en cours · Consultation & Pause' : 'Program running · Inspect & Pause'}
        </span>
      {:else}
        <span class="mode-pill" class:expert-pill={expertMode}>
          {expertMode ? 'Expert' : isFr ? 'Guidé' : 'Guided'}
        </span>
      {/if}
      <button
        type="button"
        class="btn quiet icon"
        aria-label={isFr ? 'Fermer la palette (Échap)' : 'Close palette (Esc)'}
        onclick={() => closePalette({ restoreFocus: true })}
      >
        <X size={15} />
      </button>
    </div>

    <div class="palette-columns">
      <div class="results-pane">
        {#if filteredItems.length === 0}
          <div class="empty-results">
            <p class="empty-title">
              {isFr
                ? 'Aucune entrée correspondante.'
                : 'No matching palette entry.'}
            </p>
            <p class="empty-sub">
              {isFr
                ? 'L’état machine reste inchangé. Essayez « palper », « alarme », « coordonnées » ou passez en mode Expert pour ST50 / COM7.'
                : 'Machine state remains unchanged. Try "probe", "fault", "coordinates", or switch to Expert mode for ST50 / COM7.'}
            </p>
          </div>
        {:else}
          <ul class="results-list" aria-label={isFr ? 'Résultats de la palette' : 'Palette results'}>
            {#each filteredItems as item, idx (item.id)}
              <li>
                <button
                  type="button"
                  class="result-row"
                  class:selected={idx === safeIndex}
                  class:row-disabled={item.disabled}
                  aria-disabled={item.disabled}
                  onmouseenter={() => {
                    selectedIndex = idx;
                  }}
                  onclick={() => {
                    selectedIndex = idx;
                    activateItem(item);
                  }}
                >
                  <span class="row-icon" data-cat={item.category}>
                    {#if item.category === 'reveal_panel'}
                      <ArrowUpRight size={14} />
                    {:else if item.category === 'pause_job'}
                      <Pause size={14} />
                    {:else if item.category === 'export_diagnostics'}
                      <Download size={14} />
                    {:else if item.detail.kind === 'alarm'}
                      <AlertTriangle size={14} />
                    {:else if item.expertOnly}
                      <Cpu size={14} />
                    {:else if item.action.kind === 'copy_coordinates'}
                      <Copy size={14} />
                    {:else}
                      <Activity size={14} />
                    {/if}
                  </span>
                  <span class="row-texts">
                    <span class="row-title">{item.title}</span>
                    <span class="row-sub">{item.subtitle}</span>
                  </span>
                  <span
                    class="row-badge"
                    class:badge-open={item.category === 'reveal_panel'}
                    class:badge-alarm={item.detail.kind === 'alarm'}
                    class:badge-expert={item.expertOnly}
                    class:badge-pause={item.category === 'pause_job'}
                  >
                    {item.badge}
                  </span>
                </button>
              </li>
            {/each}
          </ul>
        {/if}
      </div>

      <aside
        class="detail-pane"
        aria-label={isFr ? 'Détail de l’entrée sélectionnée' : 'Selected entry detail'}
      >
        {#if selectedItem}
          {@const det = selectedItem.detail}
          <div class="detail-head">
            <span class="detail-kicker">{selectedItem.badge}</span>
            <h3 class="detail-title">{selectedItem.title}</h3>
          </div>

          {#if det.kind === 'panel_safety'}
            <p class="detail-p">{isFr ? det.targetSummaryFr : det.targetSummaryEn}</p>
            <div class="notice-box info-box">
              {isFr
                ? 'Sécurité opérateur : valider par Entrée ouvre uniquement le panneau et place le focus sur ses contrôles. Aucun mouvement, palpage, zéro ou sortie n’est engagé.'
                : 'Operator safety: pressing Enter only opens the panel and focuses its controls. No motion, probing, zeroing, or output is triggered.'}
            </div>
          {:else if det.kind === 'alarm'}
            <div class="notice-box danger-box">
              <div class="kv-row">
                <span>{isFr ? 'Sévérité' : 'Severity'}</span>
                <strong class="tabular">{det.severity.toUpperCase()}</strong>
              </div>
              {#if det.code}
                <div class="kv-row">
                  <span>{isFr ? 'Code' : 'Code'}</span>
                  <code class="mono">{det.code}</code>
                </div>
              {/if}
              <p class="alarm-reason">{det.reason}</p>
            </div>
          {:else if det.kind === 'connection'}
            <div class="kv-grid">
              <div class="kv-row">
                <span>{isFr ? 'Mode' : 'Mode'}</span>
                <strong>{det.liveMode ? (isFr ? 'Machine réelle' : 'Live machine') : 'Simulation'}</strong>
              </div>
              <div class="kv-row">
                <span>{isFr ? 'Contrôleur' : 'Controller'}</span>
                <code class="mono">{det.controllerConnection}</code>
              </div>
              <div class="kv-row">
                <span>{isFr ? 'Lien démon' : 'Daemon link'}</span>
                <code class="mono">{det.daemonLink}</code>
              </div>
              <div class="kv-row">
                <span>{isFr ? 'Autorité' : 'Authority'}</span>
                <strong>{det.authority}</strong>
              </div>
              {#if det.v2xxUsbPresent !== null}
                <div class="kv-row">
                  <span>USB V2xx</span>
                  <span>{det.v2xxUsbPresent ? (isFr ? 'Présent' : 'Present') : (isFr ? 'Absent' : 'Absent')}</span>
                </div>
              {/if}
              {#if det.spindleUsbPresent !== null}
                <div class="kv-row">
                  <span>USB COM7</span>
                  <span>{det.spindleUsbPresent ? (isFr ? 'Présent' : 'Present') : (isFr ? 'Absent' : 'Absent')}</span>
                </div>
              {/if}
            </div>
          {:else if det.kind === 'st50'}
            <div class="meta-strip">
              <span class="fresh-chip" class:stale={det.stale || !det.available}>
                {formatAgeBadge(det.available, det.ageMs, det.stale)}
              </span>
              <span class="meta-source mono">
                {isFr ? 'Source' : 'Source'}: {det.source ?? '—'}
              </span>
            </div>

            {#if !det.available}
              <div class="notice-box warn-box">
                {isFr
                  ? 'Aucune trame ST50 (50 octets) n’a été collectée sur cette session. Aucune valeur décodée n’est inventée.'
                  : 'No 50-byte ST50 frame has been collected in this session. No decoded value is invented.'}
              </div>
            {:else}
              <div class="raw-frame-block">
                <span class="sub-label">{isFr ? 'Trame brute (50 octets hex)' : 'Raw frame (50-byte hex)'}</span>
                <code class="hex-dump mono">{det.rawHex ?? '—'}</code>
              </div>
              <div class="kv-grid compact">
                <div class="kv-row">
                  <span>Firmware</span>
                  <span class="mono tabular">{det.firmwareVersion ?? '—'}</span>
                </div>
                <div class="kv-row">
                  <span>IN low / high</span>
                  <span class="mono tabular">{formatHexByte(det.inputsLow)} / {formatHexByte(det.inputsHigh)}</span>
                </div>
                <div class="kv-row">
                  <span>OUT low</span>
                  <span class="mono tabular">{formatHexByte(det.outputsLow)}</span>
                </div>
                <div class="kv-row">
                  <span>{isFr ? 'Pas X / Y / Z' : 'Steps X / Y / Z'}</span>
                  <span class="mono tabular">
                    {det.axisSteps ? `${det.axisSteps[0]}, ${det.axisSteps[1]}, ${det.axisSteps[2]}` : '—'}
                  </span>
                </div>
                <div class="kv-row">
                  <span>Stream</span>
                  <span class="mono tabular">
                    {det.streamSummary ? det.streamSummary.join(' / ') : '—'}
                  </span>
                </div>
                <div class="kv-row">
                  <span>Analog</span>
                  <span class="mono tabular">
                    {det.analogRaw ? `${det.analogRaw[0]} / ${det.analogRaw[1]}` : '—'}
                  </span>
                </div>
                <div class="kv-row">
                  <span>Steps mod 65536</span>
                  <span class="mono tabular">{det.totalStepsMod65536 ?? '—'}</span>
                </div>
              </div>
            {/if}
          {:else if det.kind === 'com7'}
            <div class="notice-box warn-box">
              <strong>{isFr ? det.readbackNoticeFr : det.readbackNoticeEn}</strong>
            </div>
            <div class="meta-strip">
              <span class="fresh-chip" class:stale={det.stale || !det.available}>
                {formatAgeBadge(det.available, det.ageMs, det.stale)}
              </span>
              <span class="meta-source mono">
                {isFr ? 'Source' : 'Source'}: {det.source ?? '—'}
              </span>
            </div>
            <div class="kv-grid">
              <div class="kv-row">
                <span>{isFr ? 'Consigne relue' : 'Setpoint readback'}</span>
                <strong class="mono tabular">
                  {det.available && det.rpmSetpoint !== null ? `${det.rpmSetpoint} RPM` : '—'}
                </strong>
              </div>
              {#if det.observedAtIso}
                <div class="kv-row">
                  <span>{isFr ? 'Observée à' : 'Observed at'}</span>
                  <span class="mono tabular">{det.observedAtIso}</span>
                </div>
              {/if}
            </div>
          {:else if det.kind === 'buffer'}
            <div class="meta-strip">
              <span class="fresh-chip" class:stale={det.stale || !det.available}>
                {formatAgeBadge(det.available, det.ageMs, det.stale)}
              </span>
              <span class="meta-source mono">
                {isFr ? 'Source' : 'Source'}: {det.source ?? '—'}
              </span>
            </div>

            <div class="buffer-gauge-wrap">
              <div class="buffer-gauge-header">
                <span>{isFr ? 'Tampon matériel (8 slots)' : 'Hardware buffer (8 slots)'}</span>
                <strong class="mono tabular">
                  {det.available && det.occupiedSlots !== null
                    ? `${det.occupiedSlots} / ${det.capacitySlots}`
                    : `— / ${det.capacitySlots}`}
                </strong>
              </div>
              <div
                class="slots-grid"
                role="img"
                aria-label={det.available && det.occupiedSlots !== null
                  ? `${det.occupiedSlots} / ${det.capacitySlots}`
                  : isFr
                    ? 'État du tampon inconnu'
                    : 'Buffer state unknown'}
              >
                {#each { length: det.capacitySlots } as _, slotIdx}
                  {@const isOccupied =
                    det.available && det.occupiedSlots !== null && slotIdx < det.occupiedSlots}
                  <span
                    class="slot-cell"
                    class:slot-occupied={isOccupied}
                    class:slot-stale={isOccupied && det.stale}
                    class:slot-unknown={!det.available || det.occupiedSlots === null}
                  >
                    {slotIdx + 1}
                  </span>
                {/each}
              </div>
            </div>

            {#if !det.available}
              <div class="notice-box warn-box">
                {isFr
                  ? 'Occupation du tampon non observée sur cette session (aucune valeur inventée).'
                  : 'Buffer occupancy not observed in this session (no invented values).'}
              </div>
            {:else}
              <div class="kv-grid compact">
                <div class="kv-row">
                  <span>{isFr ? 'Slots libres' : 'Free slots'}</span>
                  <span class="mono tabular">{det.freeSlots ?? '—'}</span>
                </div>
                <div class="kv-row">
                  <span>{isFr ? 'Blocs envoyés' : 'Blocks buffered'}</span>
                  <span class="mono tabular">{det.blocksBufferedTotal ?? '—'}</span>
                </div>
                <div class="kv-row">
                  <span>{isFr ? 'Blocs confirmés' : 'Blocks confirmed'}</span>
                  <span class="mono tabular">{det.blocksConfirmedTotal ?? '—'}</span>
                </div>
              </div>
            {/if}
          {:else if det.kind === 'coordinates'}
            <div class="raw-frame-block">
              <span class="sub-label">{isFr ? 'Aperçu presse-papiers' : 'Clipboard preview'}</span>
              <code class="hex-dump mono tabular">{det.clipboardText}</code>
            </div>
          {:else if det.kind === 'simple'}
            <p class="detail-p">{isFr ? det.descriptionFr : det.descriptionEn}</p>
          {/if}
        {/if}
      </aside>
    </div>

    <div class="palette-footer">
      <div class="kbd-hints">
        <span><kbd>↑</kbd><kbd>↓</kbd> {isFr ? 'naviguer' : 'navigate'}</span>
        <span>
          <kbd><CornerDownLeft size={11} /></kbd>
          {selectedItem?.category === 'reveal_panel'
            ? isFr
              ? 'ouvrir le panneau'
              : 'open panel'
            : isFr
              ? 'valider'
              : 'select'}
        </span>
        <span><kbd>Esc</kbd> {isFr ? 'fermer' : 'close'}</span>
      </div>
      {#if feedbackMsg}
        <span class="feedback-pill" role="status">{feedbackMsg}</span>
      {:else}
        <span class="safety-hint">
          {isFr ? 'Pause et Stop restent accessibles en direct' : 'Pause & Stop remain directly accessible'}
        </span>
      {/if}
    </div>
  </div>
{/if}

<style>
  /* Ancrée sur les colonnes gauche + centrale en réservant systématiquement la colonne
     droite (`316px` > 1180px, `288px` <= 1180px) pour ne JAMAIS recouvrir `Pause` ni `Stop`. */
  .palette-shell {
    position: fixed;
    top: 46px;
    left: max(12px, calc((100vw - 316px - min(780px, calc(100vw - 340px))) / 2));
    z-index: 90;
    width: min(780px, calc(100vw - 340px));
    max-height: min(520px, calc(100vh - 64px));
    display: flex;
    flex-direction: column;
    background: var(--bg-elevated);
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-lg);
    box-shadow: var(--shadow-pop);
    overflow: hidden;
  }

  @media (max-width: 1180px) {
    .palette-shell {
      left: max(12px, calc((100vw - 288px - min(780px, calc(100vw - 312px))) / 2));
      width: min(780px, calc(100vw - 312px));
    }
  }

  .search-bar {
    display: flex;
    align-items: center;
    gap: var(--s2);
    padding: var(--s2) var(--s3);
    background: var(--bg-panel);
    border-bottom: 1px solid var(--border);
    color: var(--text-secondary);
  }

  .search-input {
    flex: 1;
    min-width: 0;
    height: var(--control-h);
    border: 0;
    background: transparent;
    color: var(--text-primary);
    font-size: var(--fs-md);
    outline: none;
  }

  .search-input::placeholder {
    color: var(--text-muted);
  }

  .mode-pill {
    font-size: var(--fs-xs);
    font-weight: 600;
    padding: 2px var(--s2);
    border-radius: var(--radius);
    background: var(--neutral-tint);
    border: 1px solid var(--border);
    color: var(--text-secondary);
    white-space: nowrap;
  }

  .mode-pill.expert-pill {
    background: var(--accent-tint);
    border-color: var(--accent);
    color: var(--accent-text);
  }

  .mode-pill.running-pill {
    background: var(--warning-tint);
    border-color: var(--warning-border);
    color: var(--warning);
  }

  .palette-columns {
    display: grid;
    grid-template-columns: minmax(0, 1.2fr) minmax(260px, 0.95fr);
    min-height: 0;
    flex: 1;
  }

  @media (max-width: 720px) {
    .palette-columns {
      grid-template-columns: 1fr;
    }
  }

  .results-pane {
    overflow-y: auto;
    max-height: 390px;
    padding: var(--s1);
    border-right: 1px solid var(--border);
  }

  .results-list {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .result-row {
    width: 100%;
    display: flex;
    align-items: center;
    gap: var(--s2);
    padding: var(--s2);
    border: 1px solid transparent;
    border-radius: var(--radius);
    background: transparent;
    text-align: left;
    color: var(--text-primary);
  }

  .result-row:hover {
    background: var(--bg-hover);
  }

  .result-row.selected {
    background: var(--bg-selected);
    border-color: var(--accent);
  }

  .result-row.row-disabled {
    opacity: 0.65;
    cursor: not-allowed;
  }

  .row-icon {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 24px;
    height: 24px;
    border-radius: var(--radius);
    background: var(--bg-control);
    border: 1px solid var(--border);
    color: var(--text-secondary);
    flex-shrink: 0;
  }

  .row-icon[data-cat='reveal_panel'] {
    color: var(--accent-text);
  }

  .row-icon[data-cat='pause_job'] {
    background: var(--warning-tint);
    border-color: var(--warning-border);
    color: var(--warning);
  }

  .row-texts {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 1px;
  }

  .row-title {
    font-size: var(--fs-sm);
    font-weight: 500;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .row-sub {
    font-size: var(--fs-xs);
    color: var(--text-muted);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .row-badge {
    font-size: var(--fs-xs);
    padding: 1px 6px;
    border-radius: var(--radius);
    background: var(--neutral-tint);
    border: 1px solid var(--border);
    color: var(--text-secondary);
    white-space: nowrap;
    flex-shrink: 0;
  }

  .row-badge.badge-open {
    background: var(--accent-tint);
    color: var(--accent-text);
  }

  .row-badge.badge-alarm {
    background: var(--danger-tint);
    border-color: var(--danger-border);
    color: var(--danger-text);
  }

  .row-badge.badge-expert {
    background: var(--info-tint);
    color: var(--info);
  }

  .row-badge.badge-pause {
    background: var(--warning-tint);
    border-color: var(--warning-border);
    color: var(--warning);
  }

  .empty-results {
    padding: var(--s4);
    color: var(--text-secondary);
  }

  .empty-title {
    margin: 0 0 var(--s1);
    font-weight: 600;
    color: var(--text-primary);
  }

  .empty-sub {
    margin: 0;
    font-size: var(--fs-sm);
    color: var(--text-muted);
  }

  .detail-pane {
    padding: var(--s3);
    background: var(--bg-panel);
    overflow-y: auto;
    max-height: 390px;
    display: flex;
    flex-direction: column;
    gap: var(--s2);
  }

  .detail-head {
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding-bottom: var(--s2);
    border-bottom: 1px solid var(--divider);
  }

  .detail-kicker {
    font-size: var(--fs-xs);
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--text-section);
  }

  .detail-title {
    margin: 0;
    font-size: var(--fs-md);
    font-weight: 600;
    color: var(--text-primary);
  }

  .detail-p {
    margin: 0;
    font-size: var(--fs-sm);
    color: var(--text-secondary);
    line-height: 1.45;
  }

  .notice-box {
    padding: var(--s2);
    border-radius: var(--radius);
    font-size: var(--fs-xs);
    line-height: 1.45;
    border: 1px solid var(--border);
    background: var(--bg-control);
  }

  .info-box {
    background: var(--info-tint);
    color: var(--text-primary);
  }

  .warn-box {
    background: var(--warning-tint);
    border-color: var(--warning-border);
    color: var(--text-primary);
  }

  .danger-box {
    background: var(--danger-tint);
    border-color: var(--danger-border);
    color: var(--text-primary);
    display: flex;
    flex-direction: column;
    gap: var(--s1);
  }

  .alarm-reason {
    margin: var(--s1) 0 0;
    font-size: var(--fs-sm);
    color: var(--text-primary);
  }

  .meta-strip {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--s2);
    flex-wrap: wrap;
  }

  .fresh-chip {
    font-size: var(--fs-xs);
    font-weight: 600;
    padding: 1px 6px;
    border-radius: var(--radius);
    background: var(--success-tint);
    border: 1px solid var(--success-border);
    color: var(--success);
  }

  .fresh-chip.stale {
    background: var(--warning-tint);
    border-color: var(--warning-border);
    color: var(--warning);
  }

  .meta-source {
    font-size: var(--fs-xs);
    color: var(--text-muted);
  }

  .raw-frame-block {
    display: flex;
    flex-direction: column;
    gap: var(--s1);
  }

  .sub-label {
    font-size: var(--fs-xs);
    color: var(--text-section);
    font-weight: 600;
  }

  .hex-dump {
    display: block;
    padding: var(--s2);
    background: var(--bg-control);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    font-size: var(--fs-xs);
    word-break: break-all;
    line-height: 1.45;
    color: var(--text-primary);
  }

  .mono {
    font-family: var(--mono);
  }

  .kv-grid {
    display: flex;
    flex-direction: column;
    gap: var(--s1);
  }

  .kv-grid.compact {
    font-size: var(--fs-xs);
  }

  .kv-row {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: var(--s2);
    font-size: var(--fs-xs);
    padding: 2px 0;
    border-bottom: 1px solid var(--divider);
  }

  .kv-row > span:first-child {
    color: var(--text-muted);
  }

  .buffer-gauge-wrap {
    display: flex;
    flex-direction: column;
    gap: var(--s1);
    padding: var(--s2);
    background: var(--bg-control);
    border: 1px solid var(--border);
    border-radius: var(--radius);
  }

  .buffer-gauge-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    font-size: var(--fs-xs);
    color: var(--text-secondary);
  }

  .slots-grid {
    display: grid;
    grid-template-columns: repeat(8, 1fr);
    gap: var(--s1);
  }

  .slot-cell {
    height: 22px;
    display: flex;
    align-items: center;
    justify-content: center;
    font-family: var(--mono);
    font-size: var(--fs-xs);
    border-radius: var(--radius);
    background: var(--track);
    border: 1px solid var(--border);
    color: var(--text-muted);
  }

  .slot-cell.slot-occupied {
    background: var(--accent-tint);
    border-color: var(--accent);
    color: var(--accent-text);
    font-weight: 600;
  }

  .slot-cell.slot-stale {
    background: var(--warning-tint);
    border-color: var(--warning-border);
    color: var(--warning);
  }

  .slot-cell.slot-unknown {
    border-style: dashed;
    color: var(--text-disabled);
  }

  .palette-footer {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--s2);
    padding: var(--s1) var(--s3);
    background: var(--bg-chrome);
    border-top: 1px solid var(--border);
    font-size: var(--fs-xs);
    color: var(--text-muted);
  }

  .kbd-hints {
    display: flex;
    align-items: center;
    gap: var(--s3);
    flex-wrap: wrap;
  }

  .kbd-hints span {
    display: inline-flex;
    align-items: center;
    gap: 4px;
  }

  kbd {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-width: 18px;
    height: 18px;
    padding: 0 4px;
    border-radius: var(--radius);
    background: var(--bg-elevated);
    border: 1px solid var(--border-strong);
    font-family: var(--mono);
    font-size: var(--fs-xs);
    color: var(--text-secondary);
  }

  .feedback-pill {
    padding: 1px var(--s2);
    border-radius: var(--radius);
    background: var(--success-tint);
    border: 1px solid var(--success-border);
    color: var(--success);
    font-weight: 600;
  }

  .safety-hint {
    color: var(--text-secondary);
  }
</style>
