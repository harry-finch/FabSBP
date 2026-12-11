<script lang="ts">
  // Fenêtre de gestion de la télécommande mobile Wi-Fi (`R-031`).
  // Repose sur `Dialog.svelte`, expose l'ouverture à durée bornée (15 / 30 / 60 min),
  // les URL HTTPS locales sans secret intégré, le mot de passe temporaire de session,
  // l'empreinte SHA-256 et l'export du certificat CA atelier (`.pem`), l'arbitrage clair
  // de qui a la main (`Poste principal` vs `Mobile : <device_label>`), la révocation
  // immédiate et la fermeture de session.
  import {
    Smartphone,
    ShieldCheck,
    Copy,
    Check,
    Download,
    Wifi,
    WifiOff,
    UserX,
    Clock,
    Lock,
  } from '@lucide/svelte';
  import { onMount } from 'svelte';
  import Dialog from './Dialog.svelte';
  import { i18n, t } from '../lib/i18n.svelte';
  import { mock } from '../lib/mockMachine.svelte';
  import { daemon, type RemoteSessionStatusDto } from '../lib/daemonClient.svelte';

  type DurationMinutes = 15 | 30 | 60;
  const DURATION_OPTIONS: DurationMinutes[] = [15, 30, 60];

  let {
    status = undefined,
    displayUnits = 'mm',
    oneTimePassword = null,
    onclose,
    onstartsession,
    onstopsession,
    onrevokeclient,
    onexportca,
  }: {
    status?: RemoteSessionStatusDto | null;
    displayUnits?: 'mm' | 'in' | string;
    oneTimePassword?: string | null;
    onclose: () => void;
    onstartsession?: (
      ttlSecs: number,
      locale: string,
      units: string,
      address?: string,
    ) => Promise<{ status: RemoteSessionStatusDto; oneTimePassword: string }>;
    onstopsession?: () => Promise<void>;
    onrevokeclient?: () => Promise<void>;
    onexportca?: () => Promise<{ pem: string; fingerprintSha256: string }>;
  } = $props();

  let selectedMinutes = $state<DurationMinutes>(30);
  let localStatusOverride = $state<RemoteSessionStatusDto | null>(null);
  let localOtp = $state<string | null>(null);
  let exportedFingerprint = $state<string | null>(null);
  let addresses = $state<string[]>([]);
  let address = $state('');
  onMount(() => {
    if (daemon.isTauri) void daemon.listRemoteAddresses().then((items) => {
      addresses = items;
      if (items.length === 1) address = items[0];
    }).catch((err) => { errorMessage = String(err); });
  });
  let busyAction = $state<'start' | 'stop' | 'revoke' | 'export_ca' | null>(null);
  let errorMessage = $state<string | null>(null);
  let copiedKey = $state<string | null>(null);
  let nowEpochMs = $state(Date.now());

  let copyResetTimer: ReturnType<typeof setTimeout> | null = null;

  const isFr = $derived(i18n.locale === 'fr');

  const effectiveStatus = $derived<RemoteSessionStatusDto | null>(
    status !== undefined ? status : (daemon.snapshot?.remote_control ?? localStatusOverride),
  );

  const isActive = $derived(Boolean(effectiveStatus?.active));

  const activePassword = $derived(isActive ? (localOtp ?? oneTimePassword) : null);

  const remainingSeconds = $derived.by(() => {
    const st = effectiveStatus;
    if (!st || !st.active) return 0;
    if (typeof st.expires_at_epoch_ms === 'number' && Number.isFinite(st.expires_at_epoch_ms)) {
      return Math.max(0, Math.ceil((st.expires_at_epoch_ms - nowEpochMs) / 1000));
    }
    return Math.max(0, Math.floor(st.remaining_secs ?? 0));
  });

  /** Garantit qu'aucun identifiant ni paramètre secret ne figure jamais dans une URL affichée ou copiée. */
  function sanitizeHttpsUrl(rawUrl: string): string {
    try {
      const parsed = new URL(rawUrl);
      parsed.username = '';
      parsed.password = '';
      for (const key of [...parsed.searchParams.keys()]) {
        if (/(password|one_time_password|token|secret|otp|key|auth)/i.test(key)) {
          parsed.searchParams.delete(key);
        }
      }
      return parsed.toString().replace(/\/$/, parsed.pathname === '/' ? '' : '/');
    } catch {
      return rawUrl.replace(/\/\/[^/@]+@/, '//').replace(/[?&](password|token|otp|secret)=[^&#]*/gi, '');
    }
  }

  const safeListenUrls = $derived.by(() => {
    const st = effectiveStatus;
    if (!st || !st.active) return [];
    const rawList =
      st.listen_urls && st.listen_urls.length > 0
        ? st.listen_urls
        : st.listen_port
          ? [`https://127.0.0.1:${st.listen_port}`]
          : [];
    return rawList.map((u) => sanitizeHttpsUrl(u));
  });

  const caFingerprint = $derived(
    effectiveStatus?.tls_ca_fingerprint_sha256 ?? exportedFingerprint ?? null,
  );

  const controllerOwnerLabel = $derived.by(() => {
    const st = effectiveStatus;
    if (!st || !st.active) {
      return isFr ? 'Poste principal' : 'Main workstation';
    }
    if (st.active_controller === 'mobile') {
      const device = st.connected_client?.device_label?.trim() || st.connected_client?.client_id || (isFr ? 'Appareil mobile' : 'Mobile device');
      return isFr ? `Mobile : ${device}` : `Mobile: ${device}`;
    }
    return isFr ? 'Poste principal' : 'Main workstation';
  });

  function formatCountdown(totalSecs: number): string {
    const clamped = Math.max(0, Math.floor(totalSecs));
    const hrs = Math.floor(clamped / 3600);
    const mins = Math.floor((clamped % 3600) / 60);
    const secs = clamped % 60;
    const mm = String(mins).padStart(2, '0');
    const ss = String(secs).padStart(2, '0');
    if (hrs > 0) {
      return `${String(hrs).padStart(2, '0')}:${mm}:${ss}`;
    }
    return `${mm}:${ss}`;
  }

  // Horloge locale 1 Hz pendant une session active + purge du mot de passe à expiration.
  $effect(() => {
    if (!isActive) {
      localOtp = null;
      return;
    }
    nowEpochMs = Date.now();
    const timer = setInterval(() => {
      nowEpochMs = Date.now();
    }, 1000);
    return () => clearInterval(timer);
  });

  $effect(() => {
    if (isActive && remainingSeconds === 0 && effectiveStatus?.expires_at_epoch_ms) {
      localOtp = null;
    }
  });

  async function copyToClipboard(key: string, value: string) {
    try {
      await navigator.clipboard.writeText(value);
      copiedKey = key;
      if (copyResetTimer !== null) clearTimeout(copyResetTimer);
      copyResetTimer = setTimeout(() => {
        copiedKey = null;
        copyResetTimer = null;
      }, 2000);
    } catch {
      errorMessage = isFr
        ? 'Impossible d’accéder au presse-papiers sur cet environnement.'
        : 'Clipboard access unavailable in this environment.';
    }
  }

  function downloadPemFile(pem: string) {
    if (typeof document === 'undefined' || typeof URL === 'undefined') return;
    const blob = new Blob([pem], { type: 'application/x-pem-file;charset=utf-8' });
    const url = URL.createObjectURL(blob);
    const anchor = document.createElement('a');
    anchor.href = url;
    anchor.download = 'fabsbp-workshop-ca.pem';
    document.body.appendChild(anchor);
    anchor.click();
    anchor.remove();
    setTimeout(() => URL.revokeObjectURL(url), 1000);
  }

  async function handleStartSession() {
    errorMessage = null;
    busyAction = 'start';
    try {
      const ttlSecs = selectedMinutes * 60;
      if (onstartsession) {
        const res = await onstartsession(ttlSecs, i18n.locale, displayUnits, address);
        localStatusOverride = res.status;
        localOtp = res.oneTimePassword;
      } else if (daemon.isTauri) {
        const res = await daemon.startRemoteSession(ttlSecs, i18n.locale, displayUnits, address);
        localStatusOverride = res.status;
        localOtp = res.oneTimePassword;
      } else {
        errorMessage = isFr
          ? 'Le démon local FabSBP (mode Tauri) est requis pour ouvrir un port HTTPS sur le Wi-Fi atelier.'
          : 'Local FabSBP daemon (Tauri runtime) is required to bind an HTTPS listener on workshop Wi-Fi.';
      }
    } catch (err) {
      errorMessage = err instanceof Error ? err.message : String(err);
    } finally {
      busyAction = null;
    }
  }

  async function handleStopSession() {
    errorMessage = null;
    busyAction = 'stop';
    try {
      if (onstopsession) {
        await onstopsession();
      } else if (daemon.isTauri) {
        await daemon.stopRemoteSession();
      }
      localOtp = null;
      localStatusOverride = null;
    } catch (err) {
      errorMessage = err instanceof Error ? err.message : String(err);
    } finally {
      busyAction = null;
    }
  }

  async function handleRevokeClient() {
    errorMessage = null;
    busyAction = 'revoke';
    try {
      if (onrevokeclient) {
        await onrevokeclient();
      } else if (daemon.isTauri) {
        await daemon.revokeRemoteClient();
      }
      localOtp = null;
      localStatusOverride = null;
    } catch (err) {
      errorMessage = err instanceof Error ? err.message : String(err);
    } finally {
      busyAction = null;
    }
  }

  async function handleExportCa() {
    errorMessage = null;
    busyAction = 'export_ca';
    try {
      const cert = onexportca
        ? await onexportca()
        : daemon.isTauri
          ? await daemon.exportRemoteCaCert()
          : null;
      if (!cert) {
        errorMessage = isFr
          ? 'Export du certificat CA disponible uniquement lorsque le démon FabSBP est connecté.'
          : 'CA certificate export is only available when connected to the FabSBP daemon.';
        return;
      }
      exportedFingerprint = cert.fingerprintSha256;
      downloadPemFile(cert.pem);
    } catch (err) {
      errorMessage = err instanceof Error ? err.message : String(err);
    } finally {
      busyAction = null;
    }
  }
</script>

<Dialog
  title={isFr ? 'Télécommande mobile Wi-Fi' : 'Mobile Wi-Fi Pendant'}
  width={580}
  {onclose}
>
  {#if errorMessage}
    <div class="alert-banner danger" role="alert">
      {errorMessage}
    </div>
  {/if}

  {#if !isActive}
    <!-- MODE FERMÉ -->
    <div class="status-card closed-card">
      <div class="status-icon">
        <WifiOff size={18} />
      </div>
      <div class="status-copy">
        <strong>
          {isFr ? 'Session mobile fermée (aucun port en écoute)' : 'Mobile session closed (no port listening)'}
        </strong>
        <span>
          {isFr
            ? 'Ouvre à la demande un accès HTTPS chiffré sur le Wi-Fi local de l’atelier pour positionner X/Y/Z, préparer le palpage Z0 ou commander Pause / Stop près du brut.'
            : 'Opens an on-demand encrypted HTTPS endpoint on local workshop Wi-Fi for X/Y/Z jogging, Z0 probing setup, or Pause / Stop near the stock.'}
        </span>
      </div>
    </div>

    <div class="security-rules">
      <h3>{isFr ? 'Garde-fous de sécurité' : 'Safety guardrails'}</h3>
      <ul>
        <li>
          <ShieldCheck size={14} />
          <span>
            {isFr
              ? 'Un seul appareil autorisé à la fois ; les commandes Pause et Stop du poste restent prioritaires.'
              : 'Single mobile device allowed at a time; workstation Pause and Stop remain priority controls.'}
          </span>
        </li>
        <li>
          <Lock size={14} />
          <span>
            {isFr
              ? 'Mot de passe temporaire à usage de session (jamais inclus dans l’URL ni dans les journaux).'
              : 'Temporary session password (never embedded in URLs or logs).'}
          </span>
        </li>
        <li>
          <Smartphone size={14} />
          <span>
            {isFr
              ? 'Aucun départ ou reprise de programme, aucun allumage broche ni référencement XY depuis le mobile. Gardez l’arrêt d’urgence matériel à portée.'
              : 'No job start/resume, spindle activation, or XY homing from mobile. Keep physical E-Stop within reach.'}
          </span>
        </li>
      </ul>
    </div>

    {#if daemon.isTauri}
      <label>{isFr ? 'Adresse du réseau atelier' : 'Workshop network address'}
        <select bind:value={address}>
          <option value="">{addresses.length ? (isFr ? 'Choisir une adresse' : 'Select an address') : (isFr ? 'Aucune adresse disponible' : 'No address available')}</option>
          {#each addresses as ip}<option value={ip}>{ip}</option>{/each}
        </select>
      </label>
    {/if}
    <div class="duration-section">
      <h3>{isFr ? 'Durée de validité de la session' : 'Session validity duration'}</h3>
      <div
        class="segmented"
        role="radiogroup"
        aria-label={isFr ? 'Durée de la session mobile' : 'Mobile session duration'}
      >
        {#each DURATION_OPTIONS as mins (mins)}
          <button
            type="button"
            role="radio"
            aria-checked={selectedMinutes === mins}
            class="seg-btn tabular"
            class:active={selectedMinutes === mins}
            onclick={() => {
              selectedMinutes = mins;
            }}
          >
            {mins} min
          </button>
        {/each}
      </div>
    </div>

    {#if caFingerprint}
      <div class="fingerprint-box">
        <span class="field-label">
          {isFr ? 'Empreinte SHA-256 du certificat CA atelier' : 'Workshop CA SHA-256 fingerprint'}
        </span>
        <code class="mono">{caFingerprint}</code>
      </div>
    {/if}
  {:else}
    <!-- MODE OUVERT -->
    <div class="open-top-grid">
      <div class="countdown-card" class:expiring={remainingSeconds > 0 && remainingSeconds <= 120}>
        <span class="card-kicker">
          <Wifi size={13} />
          {isFr ? 'Session Wi-Fi active' : 'Wi-Fi session active'}
        </span>
        <div class="countdown-row">
          <Clock size={16} />
          <strong class="countdown-digits tabular">{formatCountdown(remainingSeconds)}</strong>
        </div>
        <span class="card-sub">
          {isFr ? 'Fermeture et invalidation automatiques à l’échéance' : 'Automatic close & credential invalidation on expiry'}
        </span>
      </div>

      <div
        class="owner-card"
        class:mobile-has-control={effectiveStatus?.active_controller === 'mobile'}
      >
        <span class="card-kicker">
          <Smartphone size={13} />
          {isFr ? 'Qui a la main' : 'Active controller'}
        </span>
        <strong class="owner-name">{controllerOwnerLabel}</strong>
        <span class="card-sub">
          {#if effectiveStatus?.connected_client}
            {isFr
              ? `Appareil connecté : ${effectiveStatus.connected_client.device_label}`
              : `Connected device: ${effectiveStatus.connected_client.device_label}`}
          {:else}
            {isFr ? 'Aucun mobile authentifié pour l’instant' : 'No authenticated mobile device yet'}
          {/if}
        </span>
      </div>
    </div>

    <div class="field-group">
      <h3>{isFr ? 'Adresse(s) HTTPS locales (sans mot de passe)' : 'Local HTTPS URL(s) (password-free)'}</h3>
      {#if safeListenUrls.length === 0}
        <p class="muted-note">
          {isFr ? 'Aucune interface réseau détectée.' : 'No network listener URL reported.'}
        </p>
      {:else}
        <div class="url-list">
          {#each safeListenUrls as url, idx (url)}
            {@const key = `url-${idx}`}
            <div class="copy-row">
              <code class="mono copy-val">{url}</code>
              <button
                type="button"
                class="btn"
                onclick={() => void copyToClipboard(key, url)}
              >
                {#if copiedKey === key}
                  <Check size={14} />
                  {isFr ? 'Copié' : 'Copied'}
                {:else}
                  <Copy size={14} />
                  {isFr ? 'Copier l’URL' : 'Copy URL'}
                {/if}
              </button>
            </div>
          {/each}
        </div>
      {/if}
    </div>

    <div class="field-group">
      <h3>{isFr ? 'Mot de passe temporaire de session' : 'Temporary session password'}</h3>
      {#if activePassword}
        <div class="copy-row password-row">
          <code class="mono tabular password-val">{activePassword}</code>
          <button
            type="button"
            class="btn"
            onclick={() => void copyToClipboard('otp', activePassword)}
          >
            {#if copiedKey === 'otp'}
              <Check size={14} />
              {isFr ? 'Copié' : 'Copied'}
            {:else}
              <Copy size={14} />
              {isFr ? 'Copier le mot de passe' : 'Copy password'}
            {/if}
          </button>
        </div>
      {:else}
        <p class="muted-note">
          {isFr
            ? 'Le mot de passe temporaire n’est transmis qu’à l’ouverture initiale de la session. Fermez puis rouvrez la session pour générer un nouveau code.'
            : 'The temporary password is only shown when starting the session. Close and reopen the session to generate a fresh code.'}
        </p>
      {/if}
    </div>

    <div class="field-group">
      <h3>{isFr ? 'Identité TLS du poste (certificat CA atelier)' : 'Workstation TLS identity (workshop CA)'}</h3>
      <div class="ca-card">
        <div class="ca-meta">
          <span class="field-label">{isFr ? 'Empreinte SHA-256 CA' : 'CA SHA-256 fingerprint'}</span>
          <code class="mono fingerprint-val">{caFingerprint ?? '—'}</code>
        </div>
        <button
          type="button"
          class="btn"
          disabled={busyAction !== null}
          onclick={() => void handleExportCa()}
        >
          <Download size={14} />
          {isFr ? 'Télécharger CA (.pem)' : 'Download CA (.pem)'}
        </button>
      </div>
    </div>
  {/if}

  {#snippet footer()}
    {#if mock.canPause || mock.canStop}
      <div class="modal-footer-bar">
        <button type="button" class="btn" disabled={!mock.canPause} onclick={() => mock.requestPause()}>{t('safety.pause')}</button>
        <button type="button" class="btn danger-outline" disabled={!mock.canStop} onclick={() => mock.requestStop()}>{t('safety.stop')}</button>
      </div>
    {/if}
    <div class="modal-footer-bar">
      {#if !isActive}
        <button
          type="button"
          class="btn"
          disabled={busyAction !== null}
          onclick={() => void handleExportCa()}
        >
          <Download size={14} />
          {isFr ? 'Exporter le certificat CA atelier (.pem)' : 'Export workshop CA certificate (.pem)'}
        </button>
        <div class="footer-right">
          <button type="button" class="btn quiet" onclick={onclose}>
            {isFr ? 'Fermer' : 'Close'}
          </button>
          <button
            type="button"
            class="btn primary"
            disabled={busyAction !== null || (daemon.isTauri && !address)}
            onclick={() => void handleStartSession()}
          >
            <Wifi size={14} />
            {busyAction === 'start'
              ? isFr
                ? 'Ouverture…'
                : 'Starting…'
              : isFr
                ? `Ouvrir la session (${selectedMinutes} min)`
                : `Open session (${selectedMinutes} min)`}
          </button>
        </div>
      {:else}
        <button
          type="button"
          class="btn revoke-btn"
          disabled={busyAction !== null}
          onclick={() => void handleRevokeClient()}
        >
          <UserX size={14} />
          {isFr ? 'Révoquer l’appareil et fermer la session' : 'Revoke device and close session'}
        </button>
        <div class="footer-right">
          <button
            type="button"
            class="btn danger-outline"
            disabled={busyAction !== null}
            onclick={() => void handleStopSession()}
          >
            <WifiOff size={14} />
            {isFr ? 'Fermer la session Wi-Fi' : 'Close Wi-Fi session'}
          </button>
        </div>
      {/if}
    </div>
  {/snippet}
</Dialog>

<style>
  .alert-banner {
    padding: var(--s2) var(--s3);
    border-radius: var(--radius);
    font-size: var(--fs-sm);
    border: 1px solid var(--border);
  }

  .alert-banner.danger {
    background: var(--danger-tint);
    border-color: var(--danger-border);
    color: var(--danger-text);
  }

  .status-card {
    display: flex;
    align-items: flex-start;
    gap: var(--s3);
    padding: var(--s3);
    border-radius: var(--radius);
    background: var(--bg-panel);
    border: 1px solid var(--border);
  }

  .status-icon {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 32px;
    height: 32px;
    border-radius: var(--radius);
    background: var(--bg-control);
    border: 1px solid var(--border);
    color: var(--text-secondary);
    flex-shrink: 0;
  }

  .status-copy {
    display: flex;
    flex-direction: column;
    gap: var(--s1);
    font-size: var(--fs-sm);
    color: var(--text-secondary);
  }

  .status-copy strong {
    color: var(--text-primary);
    font-size: var(--fs-md);
  }

  .security-rules ul {
    list-style: none;
    margin: var(--s1) 0 0;
    padding: var(--s2) var(--s3);
    background: var(--bg-panel);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    display: flex;
    flex-direction: column;
    gap: var(--s2);
  }

  .security-rules li {
    display: flex;
    align-items: flex-start;
    gap: var(--s2);
    font-size: var(--fs-sm);
    color: var(--text-secondary);
    line-height: 1.45;
  }

  .security-rules li :global(svg) {
    margin-top: 2px;
    color: var(--info);
    flex-shrink: 0;
  }

  .duration-section {
    display: flex;
    flex-direction: column;
    gap: var(--s2);
  }

  .segmented {
    display: inline-grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 2px;
    padding: 2px;
    background: var(--segment-track);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    max-width: 280px;
  }

  .seg-btn {
    height: var(--control-h);
    border: 1px solid transparent;
    border-radius: var(--radius);
    background: transparent;
    color: var(--text-secondary);
    font-size: var(--fs-sm);
    font-weight: 600;
  }

  .seg-btn:hover {
    color: var(--text-primary);
  }

  .seg-btn.active {
    background: var(--bg-elevated);
    border-color: var(--accent);
    color: var(--accent-text);
  }

  .open-top-grid {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: var(--s2);
  }

  @media (max-width: 520px) {
    .open-top-grid {
      grid-template-columns: 1fr;
    }
  }

  .countdown-card,
  .owner-card {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: var(--s3);
    border-radius: var(--radius);
    background: var(--bg-panel);
    border: 1px solid var(--border);
  }

  .countdown-card {
    background: var(--success-tint);
    border-color: var(--success-border);
  }

  .countdown-card.expiring {
    background: var(--warning-tint);
    border-color: var(--warning-border);
  }

  .owner-card.mobile-has-control {
    background: var(--accent-tint);
    border-color: var(--accent);
  }

  .card-kicker {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: var(--fs-xs);
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--text-section);
  }

  .countdown-row {
    display: flex;
    align-items: center;
    gap: var(--s2);
    color: var(--text-primary);
  }

  .countdown-digits {
    font-family: var(--mono);
    font-size: var(--fs-lg);
    letter-spacing: 0.03em;
  }

  .owner-name {
    font-size: var(--fs-md);
    color: var(--text-primary);
  }

  .card-sub {
    font-size: var(--fs-xs);
    color: var(--text-secondary);
  }

  .field-group {
    display: flex;
    flex-direction: column;
    gap: var(--s1);
  }

  .url-list {
    display: flex;
    flex-direction: column;
    gap: var(--s1);
  }

  .copy-row {
    display: flex;
    align-items: center;
    gap: var(--s2);
    padding: var(--s1) var(--s2);
    background: var(--bg-control);
    border: 1px solid var(--border);
    border-radius: var(--radius);
  }

  .copy-val {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: var(--fs-sm);
    color: var(--text-primary);
  }

  .password-row {
    background: var(--bg-panel);
    border-color: var(--border-strong);
  }

  .password-val {
    flex: 1;
    font-size: var(--fs-lg);
    font-weight: 600;
    letter-spacing: 0.08em;
    color: var(--accent-text);
  }

  .ca-card,
  .fingerprint-box {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--s2);
    padding: var(--s2) var(--s3);
    background: var(--bg-panel);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    flex-wrap: wrap;
  }

  .ca-meta {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
    flex: 1;
  }

  .field-label {
    font-size: var(--fs-xs);
    color: var(--text-muted);
  }

  .fingerprint-val {
    font-size: var(--fs-xs);
    word-break: break-all;
    color: var(--text-secondary);
  }

  .mono {
    font-family: var(--mono);
  }

  .muted-note {
    margin: 0;
    padding: var(--s2);
    background: var(--bg-panel);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    font-size: var(--fs-xs);
    color: var(--text-muted);
  }

  .modal-footer-bar {
    width: 100%;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--s2);
    flex-wrap: wrap;
  }

  .footer-right {
    display: flex;
    align-items: center;
    gap: var(--s2);
    margin-left: auto;
  }

  .revoke-btn {
    border-color: var(--warning-border);
    background: var(--warning-tint);
    color: var(--text-primary);
  }

  .danger-outline {
    border-color: var(--danger-border);
    background: var(--danger-tint);
    color: var(--danger-text);
  }
</style>
