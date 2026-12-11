// Modèle pur de la palette clavier `⌘K` / `Ctrl+K` (`R-028`).
// Sans dépendance DOM ni exécution machine : construit les entrées filtrées en FR + EN
// simultanément selon la phase courante (`running` vs hors exécution) et le mode
// (`Guidé` vs `Expert`), tout en rendant structurellement impossible l'envoi direct
// d'un mouvement, d'un palpage, d'un zéro, d'une sortie, d'un départ ou d'une reprise.

import type { V2xxDiagnosticSnapshotDto } from './diagnosticExport';

export type PaletteRevealTarget =
  | 'z_reference'
  | 'xy_origin'
  | 'homing_xy'
  | 'load_file'
  | 'alarm'
  | 'pause_reentry'
  | 'recovery'
  | 'dust'
  | 'alerts';

export type PalettePanelSectionId =
  | 'a.prog'
  | 'a.setup'
  | 'a.goto'
  | 'a.jog'
  | 'a.coords'
  | 'a.trust'
  | 'a.alerts';

export type PaletteCategory =
  | 'reveal_panel'
  | 'diagnostic_info'
  | 'immediate_ui'
  | 'export_diagnostics'
  | 'pause_job';

export type PaletteSituation =
  | 'empty'
  | 'profile'
  | 'setup'
  | 'prep'
  | 'running'
  | 'paused'
  | 'recovery'
  | 'alarm'
  | string;

export type PalettePauseStatus = 'none' | 'requested' | 'confirmed';

export type PaletteAction =
  | {
      kind: 'reveal_panel';
      sectionId: PalettePanelSectionId;
      revealTarget?: PaletteRevealTarget;
    }
  | {
      kind: 'open_remote_modal';
      target: 'remote_modal';
    }
  | {
      kind: 'inspect_only';
    }
  | {
      kind: 'toggle_units';
      nextUnits: 'mm' | 'in';
    }
  | {
      kind: 'toggle_theme';
      nextTheme: 'dark' | 'light';
    }
  | {
      kind: 'toggle_locale';
      nextLocale: 'fr' | 'en';
    }
  | {
      kind: 'toggle_mode';
      nextExpertMode: boolean;
    }
  | {
      kind: 'copy_coordinates';
      clipboardText: string;
    }
  | {
      kind: 'export_diagnostics';
    }
  | {
      kind: 'pause_job';
    };

export interface PaletteAlarmEntry {
  id?: string;
  code?: string | null;
  title: string;
  reason: string;
  severity?: 'alarm' | 'warning' | 'blocked' | string;
}

export interface PaletteCoordinatesSnapshot {
  units: 'mm' | 'in';
  provenance: string;
  provenanceLabelFr?: string;
  provenanceLabelEn?: string;
  work: { x: number | null; y: number | null; z: number | null };
  machine: { x: number | null; y: number | null; z: number | null };
}

export type PaletteDetailPayload =
  | {
      kind: 'panel_safety';
      targetSummaryFr: string;
      targetSummaryEn: string;
    }
  | {
      kind: 'connection';
      liveMode: boolean;
      controllerConnection: string;
      daemonLink: string;
      authority: string;
      v2xxUsbPresent: boolean | null;
      spindleUsbPresent: boolean | null;
    }
  | {
      kind: 'alarm';
      code: string | null;
      title: string;
      reason: string;
      severity: string;
    }
  | {
      kind: 'st50';
      available: boolean;
      source: string | null;
      ageMs: number | null;
      stale: boolean;
      observedAtIso: string | null;
      rawHex: string | null;
      firmwareVersion: number | null;
      inputsLow: number | null;
      inputsHigh: number | null;
      outputsLow: number | null;
      axisSteps: [number, number, number] | null;
      streamSummary: [number, number, number] | null;
      analogRaw: [number, number] | null;
      totalStepsMod65536: number | null;
    }
  | {
      kind: 'com7';
      available: boolean;
      readbackNoticeFr: string;
      readbackNoticeEn: string;
      rpmSetpoint: number | null;
      source: string | null;
      ageMs: number | null;
      stale: boolean;
      observedAtIso: string | null;
    }
  | {
      kind: 'buffer';
      available: boolean;
      capacitySlots: number;
      occupiedSlots: number | null;
      freeSlots: number | null;
      blocksBufferedTotal: number | null;
      blocksConfirmedTotal: number | null;
      source: string | null;
      ageMs: number | null;
      stale: boolean;
      observedAtIso: string | null;
    }
  | {
      kind: 'coordinates';
      clipboardText: string;
    }
  | {
      kind: 'simple';
      descriptionFr: string;
      descriptionEn: string;
    };

export interface PaletteItem {
  id: string;
  category: PaletteCategory;
  expertOnly: boolean;
  disabled: boolean;
  title: string;
  subtitle: string;
  badge: string;
  titleFr: string;
  titleEn: string;
  subtitleFr: string;
  subtitleEn: string;
  action: PaletteAction;
  detail: PaletteDetailPayload;
  searchIndex: string;
}

export interface BuildPaletteInput {
  locale: 'fr' | 'en';
  expertMode: boolean;
  situation: PaletteSituation;
  units: 'mm' | 'in';
  theme: 'dark' | 'light' | 'system';
  liveMode: boolean;
  controllerConnection: string;
  daemonLink?: string;
  authority: string;
  v2xxUsbPresent?: boolean | null;
  spindleUsbPresent?: boolean | null;
  coordinates: PaletteCoordinatesSnapshot;
  activeAlarms?: PaletteAlarmEntry[];
  canPause?: boolean;
  pauseStatus?: PalettePauseStatus;
  v2xxDiagnostics?: V2xxDiagnosticSnapshotDto | null;
  nowEpochMs?: number;
  staleThresholdMs?: number;
}

const DEFAULT_STALE_MS = 5000;

/**
 * Ignore la validation clavier `Enter` lorsqu'il s'agit d'une répétition auto-maintenue
 * (`repeat === true`) ou d'une autre touche, afin que maintenir `Entrée` n'exécute
 * l'ouverture ou la commande qu'une seule fois.
 */
export function shouldIgnorePaletteEnterKey(event: {
  key: string;
  repeat?: boolean;
}): boolean {
  return event.key !== 'Enter' || event.repeat === true;
}

/** Normalise une chaîne pour la recherche bilingue insensible à la casse et aux accents. */
export function normalizePaletteSearchText(text: string): string {
  return text
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '')
    .toLowerCase()
    .replace(/œ/g, 'oe')
    .replace(/æ/g, 'ae')
    .replace(/['’`]/g, ' ')
    .replace(/\s+/g, ' ')
    .trim();
}

function formatAxisVal(valueMm: number | null, units: 'mm' | 'in'): string {
  if (valueMm === null || !Number.isFinite(valueMm)) return '—';
  const converted = units === 'in' ? valueMm / 25.4 : valueMm;
  const digits = units === 'in' ? 4 : 3;
  return converted.toFixed(digits);
}

/** Formate le texte copié dans le presse-papiers avec repères Travail + Machine, unités et provenance. */
export function formatCoordinatesClipboard(
  coords: PaletteCoordinatesSnapshot,
  locale: 'fr' | 'en',
): string {
  const u = coords.units;
  const wx = formatAxisVal(coords.work.x, u);
  const wy = formatAxisVal(coords.work.y, u);
  const wz = formatAxisVal(coords.work.z, u);
  const mx = formatAxisVal(coords.machine.x, u);
  const my = formatAxisVal(coords.machine.y, u);
  const mz = formatAxisVal(coords.machine.z, u);
  const prov =
    locale === 'fr'
      ? (coords.provenanceLabelFr ?? coords.provenance)
      : (coords.provenanceLabelEn ?? coords.provenance);

  if (locale === 'fr') {
    return `Travail (${u}) : X=${wx} Y=${wy} Z=${wz} | Machine (${u}) : X=${mx} Y=${my} Z=${mz} | Provenance : ${prov}`;
  }
  return `Work (${u}): X=${wx} Y=${wy} Z=${wz} | Machine (${u}): X=${mx} Y=${my} Z=${mz} | Provenance: ${prov}`;
}

function computeObsAge(
  observedEpochMs: number | null | undefined,
  nowMs: number,
  staleThresholdMs: number,
): { ageMs: number | null; stale: boolean; observedAtIso: string | null } {
  if (typeof observedEpochMs !== 'number' || !Number.isFinite(observedEpochMs)) {
    return { ageMs: null, stale: false, observedAtIso: null };
  }
  const ageMs = Math.max(0, Math.round(nowMs - observedEpochMs));
  return {
    ageMs,
    stale: ageMs > staleThresholdMs,
    observedAtIso: new Date(observedEpochMs).toISOString(),
  };
}

function formatAgeSummary(
  available: boolean,
  ageMs: number | null,
  stale: boolean,
  locale: 'fr' | 'en',
): string {
  if (!available) {
    return locale === 'fr' ? 'Indisponible (non collecté)' : 'Unavailable (not collected)';
  }
  if (ageMs === null) {
    return locale === 'fr' ? 'Horodatage inconnu' : 'Timestamp unknown';
  }
  const ageLabel = ageMs < 1000 ? `${ageMs} ms` : `${(ageMs / 1000).toFixed(1)} s`;
  if (stale) {
    return locale === 'fr' ? `Périmée (${ageLabel})` : `Stale (${ageLabel})`;
  }
  return locale === 'fr' ? `Il y a ${ageLabel}` : `${ageLabel} ago`;
}

function makeItem(params: {
  id: string;
  category: PaletteCategory;
  expertOnly?: boolean;
  disabled?: boolean;
  locale: 'fr' | 'en';
  titleFr: string;
  titleEn: string;
  subtitleFr: string;
  subtitleEn: string;
  badgeFr: string;
  badgeEn: string;
  keywords: string[];
  action: PaletteAction;
  detail: PaletteDetailPayload;
}): PaletteItem {
  const isFr = params.locale === 'fr';
  const rawHaystack = [
    params.titleFr,
    params.titleEn,
    params.subtitleFr,
    params.subtitleEn,
    params.badgeFr,
    params.badgeEn,
    ...params.keywords,
  ].join(' ');
  const normalized = normalizePaletteSearchText(rawHaystack);
  const dehyphenated = normalized.replace(/[-_./:]/g, '');

  return {
    id: params.id,
    category: params.category,
    expertOnly: params.expertOnly ?? false,
    disabled: params.disabled ?? false,
    title: isFr ? params.titleFr : params.titleEn,
    subtitle: isFr ? params.subtitleFr : params.subtitleEn,
    badge: isFr ? params.badgeFr : params.badgeEn,
    titleFr: params.titleFr,
    titleEn: params.titleEn,
    subtitleFr: params.subtitleFr,
    subtitleEn: params.subtitleEn,
    action: params.action,
    detail: params.detail,
    searchIndex: `${normalized} ${dehyphenated}`,
  };
}

/** Construit la liste complète des entrées autorisées pour l'état courant du poste. */
export function buildPaletteItems(input: BuildPaletteInput): PaletteItem[] {
  const { locale, expertMode, situation } = input;
  const isRunning = situation === 'running';
  const nowMs =
    typeof input.nowEpochMs === 'number' && Number.isFinite(input.nowEpochMs)
      ? input.nowEpochMs
      : Date.now();
  const staleThresholdMs =
    typeof input.staleThresholdMs === 'number' && Number.isFinite(input.staleThresholdMs)
      ? input.staleThresholdMs
      : DEFAULT_STALE_MS;

  const items: PaletteItem[] = [];

  // 1. En cours d'exécution (`running`), Pause logicielle si disponible ou déjà demandée.
  if (isRunning) {
    const pauseStatus = input.pauseStatus ?? 'none';
    const canPause = Boolean(input.canPause);
    if (pauseStatus === 'requested') {
      items.push(
        makeItem({
          id: 'safety.pause_job',
          category: 'pause_job',
          disabled: true,
          locale,
          titleFr: 'Pause demandée…',
          titleEn: 'Pause requested…',
          subtitleFr: 'En attente de confirmation d’arrêt d’avance par le démon / contrôleur',
          subtitleEn: 'Awaiting feed-hold confirmation from daemon / controller',
          badgeFr: 'En cours',
          badgeEn: 'Pending',
          keywords: ['pause', 'hold', 'suspension', 'suspendre', 'programme', 'running'],
          action: { kind: 'pause_job' },
          detail: {
            kind: 'simple',
            descriptionFr:
              'La demande de pause a déjà été transmise. Le bouton Stop du poste reste actif à tout instant.',
            descriptionEn:
              'Pause has already been requested. The workstation Stop control remains active at all times.',
          },
        }),
      );
    } else if (canPause && pauseStatus === 'none') {
      items.push(
        makeItem({
          id: 'safety.pause_job',
          category: 'pause_job',
          disabled: false,
          locale,
          titleFr: 'Demander la pause du programme',
          titleEn: 'Request program pause',
          subtitleFr: 'Suspension contrôlée de l’avance (une seule demande)',
          subtitleEn: 'Controlled feed-hold suspension (single request)',
          badgeFr: 'Sécurité',
          badgeEn: 'Safety',
          keywords: ['pause', 'hold', 'suspendre', 'suspension', 'arret avance', 'feed hold'],
          action: { kind: 'pause_job' },
          detail: {
            kind: 'simple',
            descriptionFr:
              'Demande la suspension contrôlée du programme en cours. Pour un abandon immédiat, utilisez Stop sur le poste ou l’E-Stop matériel.',
            descriptionEn:
              'Requests a controlled hold of the active job. For immediate abort, use Stop on the workstation or the physical E-Stop.',
          },
        }),
      );
    }
  }

  // 2. Navigation vers les panneaux (`reveal_panel`) — strictement hors `running`.
  if (!isRunning) {
    const revealEntries: Array<{
      id: string;
      titleFr: string;
      titleEn: string;
      subtitleFr: string;
      subtitleEn: string;
      keywords: string[];
      action: PaletteAction;
    }> = [
      {
        id: 'reveal.program',
        titleFr: 'Ouvrir : Programme .sbp',
        titleEn: 'Open: .sbp Program',
        subtitleFr: 'Révèle le panneau Programme & chargement de fichier OpenSBP',
        subtitleEn: 'Reveals the Program & OpenSBP file loading panel',
        keywords: ['programme', 'program', 'fichier', 'file', 'sbp', 'opensbp', 'charger', 'load', 'job'],
        action: { kind: 'reveal_panel', sectionId: 'a.prog', revealTarget: 'load_file' },
      },
      {
        id: 'reveal.homing_xy',
        titleFr: 'Ouvrir : Référencement XY',
        titleEn: 'Open: XY Homing',
        subtitleFr: 'Révèle le réglage de prise d’origine machine XY (sans lancer le cycle)',
        subtitleEn: 'Reveals the XY machine homing panel (does not start cycle)',
        keywords: ['referencement', 'homing', 'home', 'c3', 'fins de course', 'capteurs', 'xy', 'axes'],
        action: { kind: 'reveal_panel', sectionId: 'a.setup', revealTarget: 'homing_xy' },
      },
      {
        id: 'reveal.xy_origin',
        titleFr: 'Ouvrir : Origine travail XY',
        titleEn: 'Open: XY Work Origin',
        subtitleFr: 'Révèle X0 / Y0 et les repères enregistrés (sans modifier le zéro)',
        subtitleEn: 'Reveals X0 / Y0 and saved presets (does not zero axes)',
        keywords: ['origine', 'origin', 'x0', 'y0', 'xy0', 'travail', 'work', 'piece', 'zero xy', 'repere'],
        action: { kind: 'reveal_panel', sectionId: 'a.setup', revealTarget: 'xy_origin' },
      },
      {
        id: 'reveal.z_reference',
        titleFr: 'Ouvrir : Référence Z & palpage',
        titleEn: 'Open: Z Reference & Probing',
        subtitleFr: 'Révèle le choix de surface Z0 et le palpage (aucun mouvement engagé)',
        subtitleEn: 'Reveals Z0 surface selection and probing setup (no motion triggered)',
        keywords: [
          'palper',
          'palpage',
          'probe',
          'probing',
          'z0',
          'reference z',
          'z reference',
          'cale',
          'platine',
          'touch plate',
          'surface',
          'brut',
          'martyr',
          'spoilboard',
          'stock',
          'zero z',
        ],
        action: { kind: 'reveal_panel', sectionId: 'a.setup', revealTarget: 'z_reference' },
      },
      {
        id: 'reveal.goto',
        titleFr: 'Ouvrir : Déplacement ciblé GoTo',
        titleEn: 'Open: Targeted Move (GoTo)',
        subtitleFr: 'Révèle la saisie de coordonnées cibles (sans déplacer la machine)',
        subtitleEn: 'Reveals target coordinate inputs (does not move machine)',
        keywords: ['goto', 'go to', 'deplacement cible', 'targeted move', 'aller a', 'positionner'],
        action: { kind: 'reveal_panel', sectionId: 'a.goto' },
      },
      {
        id: 'reveal.jog',
        titleFr: 'Ouvrir : Jog manuel',
        titleEn: 'Open: Manual Jog',
        subtitleFr: 'Révèle les commandes de déplacement manuel X / Y / Z',
        subtitleEn: 'Reveals manual X / Y / Z jog controls',
        keywords: ['jog', 'manuel', 'manual', 'pas', 'step', 'continu', 'continuous', 'deplacer', 'fleches'],
        action: { kind: 'reveal_panel', sectionId: 'a.jog' },
      },
      {
        id: 'reveal.spindle_dust',
        titleFr: 'Ouvrir : Broche & Aspiration',
        titleEn: 'Open: Spindle & Dust Collection',
        subtitleFr: 'Révèle les sorties broche / dépoussiérage et la confiance physique',
        subtitleEn: 'Reveals spindle / dust outputs and physical trust panel',
        keywords: [
          'broche',
          'spindle',
          'hsd',
          'aspiration',
          'dust',
          'depoussierage',
          'sorties',
          'outputs',
          'out1',
          'rpm',
        ],
        action: { kind: 'reveal_panel', sectionId: 'a.trust', revealTarget: 'dust' },
      },
      {
        id: 'reveal.coords',
        titleFr: 'Ouvrir : Coordonnées',
        titleEn: 'Open: Coordinates',
        subtitleFr: 'Révèle l’affichage des positions Travail et Machine',
        subtitleEn: 'Reveals Work and Machine position readouts',
        keywords: ['coordonnees', 'coordinates', 'dro', 'position', 'xyz', 'travail', 'machine'],
        action: { kind: 'reveal_panel', sectionId: 'a.coords' },
      },
      {
        id: 'reveal.alerts',
        titleFr: 'Ouvrir : Journal & Alertes',
        titleEn: 'Open: Log & Alerts',
        subtitleFr: 'Révèle les remarques, blocages et événements récents',
        subtitleEn: 'Reveals notices, blocking reasons and recent events',
        keywords: ['journal', 'log', 'logs', 'alertes', 'alerts', 'remarques', 'warnings', 'historique'],
        action: { kind: 'reveal_panel', sectionId: 'a.alerts', revealTarget: 'alerts' },
      },
      {
        id: 'reveal.recovery',
        titleFr: 'Ouvrir : Reprise',
        titleEn: 'Open: Recovery',
        subtitleFr: 'Révèle le plan de réconciliation et reprise guidée (sans démarrer)',
        subtitleEn: 'Reveals reconciled recovery plan (does not resume execution)',
        keywords: ['reprise', 'recovery', 'reprendre', 'resume', 'interrompu', 'reconciliation', 'journal'],
        action: { kind: 'reveal_panel', sectionId: 'a.prog', revealTarget: 'recovery' },
      },
      {
        id: 'reveal.remote_modal',
        titleFr: 'Ouvrir : Télécommande mobile Wi-Fi',
        titleEn: 'Open: Mobile Wi-Fi Pendant',
        subtitleFr: 'Ouvre la fenêtre de gestion de session mobile locale chiffrée',
        subtitleEn: 'Opens the encrypted local Wi-Fi mobile pendant session dialog',
        keywords: [
          'telecommande',
          'mobile',
          'wifi',
          'wi-fi',
          'telephone',
          'phone',
          'tablette',
          'tablet',
          'pendant',
          'remote',
          'session',
        ],
        action: { kind: 'open_remote_modal', target: 'remote_modal' },
      },
    ];

    for (const entry of revealEntries) {
      items.push(
        makeItem({
          id: entry.id,
          category: 'reveal_panel',
          locale,
          titleFr: entry.titleFr,
          titleEn: entry.titleEn,
          subtitleFr: entry.subtitleFr,
          subtitleEn: entry.subtitleEn,
          badgeFr: 'Ouvrir',
          badgeEn: 'Open',
          keywords: entry.keywords,
          action: entry.action,
          detail: {
            kind: 'panel_safety',
            targetSummaryFr: entry.subtitleFr,
            targetSummaryEn: entry.subtitleEn,
          },
        }),
      );
    }
  }

  // 3. Consultation diagnostic (`diagnostic_info` — Guidé ET Expert, y compris en `running`).
  const daemonLink = input.daemonLink ?? 'connected';
  const modeFr = input.liveMode ? 'Machine réelle' : 'Simulation';
  const modeEn = input.liveMode ? 'Live machine' : 'Simulation';
  items.push(
    makeItem({
      id: 'diag.connection',
      category: 'diagnostic_info',
      locale,
      titleFr: `État de connexion : ${input.controllerConnection} (${modeFr})`,
      titleEn: `Connection status: ${input.controllerConnection} (${modeEn})`,
      subtitleFr: `Démon : ${daemonLink} · Autorité : ${input.authority}`,
      subtitleEn: `Daemon: ${daemonLink} · Authority: ${input.authority}`,
      badgeFr: 'Consultation',
      badgeEn: 'Status',
      keywords: [
        'connexion',
        'connection',
        'controleur',
        'controller',
        'demon',
        'daemon',
        'usb',
        'etat',
        'status',
        'autorite',
        'authority',
        'online',
        'offline',
        'hors ligne',
        'simulation',
        'live',
      ],
      action: { kind: 'inspect_only' },
      detail: {
        kind: 'connection',
        liveMode: input.liveMode,
        controllerConnection: input.controllerConnection,
        daemonLink,
        authority: input.authority,
        v2xxUsbPresent: input.v2xxUsbPresent ?? null,
        spindleUsbPresent: input.spindleUsbPresent ?? null,
      },
    }),
  );

  for (const [idx, alarm] of (input.activeAlarms ?? []).entries()) {
    const codePrefix = alarm.code ? `[${alarm.code}] ` : '';
    items.push(
      makeItem({
        id: alarm.id ?? `diag.alarm.${idx + 1}`,
        category: 'diagnostic_info',
        locale,
        titleFr: `Alarme / Blocage : ${codePrefix}${alarm.title}`,
        titleEn: `Alarm / Fault: ${codePrefix}${alarm.title}`,
        subtitleFr: alarm.reason,
        subtitleEn: alarm.reason,
        badgeFr: 'Alarme',
        badgeEn: 'Fault',
        keywords: [
          'alarme',
          'alarm',
          'defaut',
          'fault',
          'erreur',
          'error',
          'blocage',
          'blocked',
          'motif',
          'reason',
          alarm.code ?? '',
          alarm.title,
          alarm.reason,
        ],
        action: { kind: 'inspect_only' },
        detail: {
          kind: 'alarm',
          code: alarm.code ?? null,
          title: alarm.title,
          reason: alarm.reason,
          severity: alarm.severity ?? 'alarm',
        },
      }),
    );
  }

  // 4. Diagnostics V2xx et export JSON — réservés strictement au mode Expert (`expertMode === true`).
  if (expertMode) {
    const v2xx = input.v2xxDiagnostics ?? null;

    // 4a. Trame ST50 (50 octets)
    const hasSt50Hex = Boolean(v2xx?.st50_raw_hex && v2xx.st50_raw_hex.trim().length > 0);
    const st50Available = Boolean(v2xx && (hasSt50Hex || v2xx.st50_observed_epoch_ms !== null));
    const st50Timing = computeObsAge(
      st50Available ? v2xx?.st50_observed_epoch_ms : null,
      nowMs,
      staleThresholdMs,
    );
    const st50AgeFr = formatAgeSummary(st50Available, st50Timing.ageMs, st50Timing.stale, 'fr');
    const st50AgeEn = formatAgeSummary(st50Available, st50Timing.ageMs, st50Timing.stale, 'en');

    items.push(
      makeItem({
        id: 'expert.v2xx.st50',
        category: 'diagnostic_info',
        expertOnly: true,
        locale,
        titleFr: st50Available
          ? `Diagnostic ST50 — fw ${v2xx?.st50_firmware_version ?? '—'} (${st50AgeFr})`
          : 'Diagnostic ST50 — Aucune trame collectée',
        titleEn: st50Available
          ? `ST50 Diagnostic — fw ${v2xx?.st50_firmware_version ?? '—'} (${st50AgeEn})`
          : 'ST50 Diagnostic — No frame collected',
        subtitleFr: `Source : ${v2xx?.source_mode ?? 'indisponible'} · ${st50AgeFr}`,
        subtitleEn: `Source: ${v2xx?.source_mode ?? 'unavailable'} · ${st50AgeEn}`,
        badgeFr: 'Expert V2xx',
        badgeEn: 'Expert V2xx',
        keywords: [
          'st50',
          'trame',
          'frame',
          '50 octets',
          '50 bytes',
          'hex',
          'firmware',
          'inputs',
          'outputs',
          'steps',
          'v2xx',
          'diagnostic',
          'debug',
        ],
        action: { kind: 'inspect_only' },
        detail: {
          kind: 'st50',
          available: st50Available,
          source: v2xx?.source_mode ?? null,
          ageMs: st50Timing.ageMs,
          stale: st50Timing.stale,
          observedAtIso: st50Timing.observedAtIso,
          rawHex: st50Available && hasSt50Hex ? v2xx!.st50_raw_hex : null,
          firmwareVersion: st50Available ? (v2xx?.st50_firmware_version ?? null) : null,
          inputsLow: st50Available ? (v2xx?.st50_inputs_low ?? null) : null,
          inputsHigh: st50Available ? (v2xx?.st50_inputs_high ?? null) : null,
          outputsLow: st50Available ? (v2xx?.st50_outputs_low ?? null) : null,
          axisSteps: st50Available ? (v2xx?.st50_axis_steps ?? null) : null,
          streamSummary: st50Available ? (v2xx?.st50_stream_summary ?? null) : null,
          analogRaw: st50Available ? (v2xx?.st50_analog_raw ?? null) : null,
          totalStepsMod65536: st50Available ? (v2xx?.st50_total_steps_mod65536 ?? null) : null,
        },
      }),
    );

    // 4b. Consigne COM7 (consigne relue — rotation physique non mesurée)
    const com7Available = Boolean(
      v2xx && (v2xx.com7_rpm_setpoint !== null || v2xx.com7_observed_epoch_ms !== null),
    );
    const com7Timing = computeObsAge(
      com7Available ? v2xx?.com7_observed_epoch_ms : null,
      nowMs,
      staleThresholdMs,
    );
    const com7RpmLabel =
      com7Available && v2xx?.com7_rpm_setpoint !== null && v2xx?.com7_rpm_setpoint !== undefined
        ? `${v2xx.com7_rpm_setpoint} tr/min`
        : '—';
    const com7RpmLabelEn =
      com7Available && v2xx?.com7_rpm_setpoint !== null && v2xx?.com7_rpm_setpoint !== undefined
        ? `${v2xx.com7_rpm_setpoint} RPM`
        : '—';

    items.push(
      makeItem({
        id: 'expert.v2xx.com7',
        category: 'diagnostic_info',
        expertOnly: true,
        locale,
        titleFr: `COM7 : ${com7RpmLabel} — Consigne COM7 relue — rotation physique non mesurée`,
        titleEn: `COM7: ${com7RpmLabelEn} — COM7 setpoint readback — physical rotation not measured`,
        subtitleFr: `Source : ${v2xx?.com7_source ?? 'indisponible'} · ${formatAgeSummary(com7Available, com7Timing.ageMs, com7Timing.stale, 'fr')}`,
        subtitleEn: `Source: ${v2xx?.com7_source ?? 'unavailable'} · ${formatAgeSummary(com7Available, com7Timing.ageMs, com7Timing.stale, 'en')}`,
        badgeFr: 'Expert V2xx',
        badgeEn: 'Expert V2xx',
        keywords: [
          'com7',
          'consigne',
          'setpoint',
          'rpm',
          'regime',
          'variateur',
          'vfd',
          'spindle',
          'broche',
          'rotation',
          'diagnostic',
        ],
        action: { kind: 'inspect_only' },
        detail: {
          kind: 'com7',
          available: com7Available,
          readbackNoticeFr: 'Consigne COM7 relue — rotation physique non mesurée',
          readbackNoticeEn: 'COM7 setpoint readback — physical rotation not measured',
          rpmSetpoint: com7Available ? (v2xx?.com7_rpm_setpoint ?? null) : null,
          source: v2xx?.com7_source ?? null,
          ageMs: com7Timing.ageMs,
          stale: com7Timing.stale,
          observedAtIso: com7Timing.observedAtIso,
        },
      }),
    );

    // 4c. Tampon de mouvement 8 emplacements
    const capacitySlots = v2xx?.buffer_capacity_slots ?? 8;
    const bufferAvailable = Boolean(
      v2xx &&
        (v2xx.buffer_occupied_slots !== null ||
          v2xx.buffer_free_slots !== null ||
          v2xx.buffer_observed_epoch_ms !== null),
    );
    const bufferTiming = computeObsAge(
      bufferAvailable ? v2xx?.buffer_observed_epoch_ms : null,
      nowMs,
      staleThresholdMs,
    );
    const occText =
      bufferAvailable && v2xx?.buffer_occupied_slots !== null && v2xx?.buffer_occupied_slots !== undefined
        ? `${v2xx.buffer_occupied_slots}/${capacitySlots}`
        : `—/${capacitySlots}`;

    items.push(
      makeItem({
        id: 'expert.v2xx.buffer',
        category: 'diagnostic_info',
        expertOnly: true,
        locale,
        titleFr: `Tampon V2xx : ${occText} emplacements occupés`,
        titleEn: `V2xx Motion Buffer: ${occText} occupied slots`,
        subtitleFr: `Source : ${v2xx?.buffer_source ?? 'indisponible'} · ${formatAgeSummary(bufferAvailable, bufferTiming.ageMs, bufferTiming.stale, 'fr')}`,
        subtitleEn: `Source: ${v2xx?.buffer_source ?? 'unavailable'} · ${formatAgeSummary(bufferAvailable, bufferTiming.ageMs, bufferTiming.stale, 'en')}`,
        badgeFr: 'Expert V2xx',
        badgeEn: 'Expert V2xx',
        keywords: [
          'tampon',
          'buffer',
          '8 emplacements',
          '8 slots',
          'slots',
          'fifo',
          'file',
          'queue',
          'v2xx',
          'diagnostic',
        ],
        action: { kind: 'inspect_only' },
        detail: {
          kind: 'buffer',
          available: bufferAvailable,
          capacitySlots,
          occupiedSlots: bufferAvailable ? (v2xx?.buffer_occupied_slots ?? null) : null,
          freeSlots: bufferAvailable ? (v2xx?.buffer_free_slots ?? null) : null,
          blocksBufferedTotal: bufferAvailable ? (v2xx?.blocks_buffered_total ?? null) : null,
          blocksConfirmedTotal: bufferAvailable ? (v2xx?.blocks_confirmed_total ?? null) : null,
          source: v2xx?.buffer_source ?? null,
          ageMs: bufferTiming.ageMs,
          stale: bufferTiming.stale,
          observedAtIso: bufferTiming.observedAtIso,
        },
      }),
    );

    // 4d. Export JSON local assaini
    items.push(
      makeItem({
        id: 'expert.export_diagnostics',
        category: 'export_diagnostics',
        expertOnly: true,
        locale,
        titleFr: 'Exporter le rapport de diagnostic JSON local',
        titleEn: 'Export local diagnostic JSON report',
        subtitleFr: 'Inclut ST50, COM7, tampon, alarmes et provenance (sans secrets ni chemins privés)',
        subtitleEn: 'Includes ST50, COM7, buffer, alarms and provenance (no secrets or personal paths)',
        badgeFr: 'Export JSON',
        badgeEn: 'JSON Export',
        keywords: [
          'exporter',
          'export',
          'json',
          'rapport',
          'report',
          'diagnostic',
          'debug',
          'telecharger',
          'download',
          'st50',
          'com7',
        ],
        action: { kind: 'export_diagnostics' },
        detail: {
          kind: 'simple',
          descriptionFr:
            'Génère localement un fichier JSON assaini à partir du dernier instantané connu, sans déclencher aucun échange USB supplémentaire.',
          descriptionEn:
            'Locally builds a sanitized JSON file from the latest known snapshot without triggering any extra USB traffic.',
        },
      }),
    );
  }

  // 5. Actions UI immédiates (`immediate_ui`).
  // 5a. Copier les coordonnées : autorisé en toute phase (y compris `running`).
  const clipboardText = formatCoordinatesClipboard(input.coordinates, locale);
  items.push(
    makeItem({
      id: 'ui.copy_coordinates',
      category: 'immediate_ui',
      locale,
      titleFr: 'Copier les coordonnées (Travail + Machine)',
      titleEn: 'Copy coordinates (Work + Machine)',
      subtitleFr: clipboardText,
      subtitleEn: clipboardText,
      badgeFr: 'Presse-papiers',
      badgeEn: 'Clipboard',
      keywords: [
        'copier',
        'copy',
        'coordonnees',
        'coordinates',
        'presse-papiers',
        'clipboard',
        'xyz',
        'travail',
        'work',
        'machine',
        'provenance',
      ],
      action: { kind: 'copy_coordinates', clipboardText },
      detail: {
        kind: 'coordinates',
        clipboardText,
      },
    }),
  );

  // 5b. Bascules d'affichage : uniquement hors exécution (`situation !== 'running'`).
  if (!isRunning) {
    const nextUnits: 'mm' | 'in' = input.units === 'mm' ? 'in' : 'mm';
    items.push(
      makeItem({
        id: 'ui.toggle_units',
        category: 'immediate_ui',
        locale,
        titleFr: `Basculer les unités vers ${nextUnits === 'mm' ? 'millimètres (mm)' : 'pouces (in)'}`,
        titleEn: `Switch display units to ${nextUnits === 'mm' ? 'millimeters (mm)' : 'inches (in)'}`,
        subtitleFr: `Unités actuelles : ${input.units}`,
        subtitleEn: `Current units: ${input.units}`,
        badgeFr: 'Action UI',
        badgeEn: 'UI Action',
        keywords: ['unites', 'units', 'mm', 'in', 'millimetres', 'pouces', 'inches', 'metric', 'imperial'],
        action: { kind: 'toggle_units', nextUnits },
        detail: {
          kind: 'simple',
          descriptionFr: 'Change uniquement l’unité d’affichage du poste sans modifier le programme chargé.',
          descriptionEn: 'Changes workstation display units only without altering the loaded program.',
        },
      }),
    );

    const nextTheme: 'dark' | 'light' = input.theme === 'light' ? 'dark' : 'light';
    items.push(
      makeItem({
        id: 'ui.toggle_theme',
        category: 'immediate_ui',
        locale,
        titleFr: `Basculer le thème vers ${nextTheme === 'dark' ? 'Sombre' : 'Clair'}`,
        titleEn: `Switch theme to ${nextTheme === 'dark' ? 'Dark' : 'Light'}`,
        subtitleFr: `Thème actuel : ${input.theme}`,
        subtitleEn: `Current theme: ${input.theme}`,
        badgeFr: 'Action UI',
        badgeEn: 'UI Action',
        keywords: ['theme', 'sombre', 'clair', 'dark', 'light', 'apparence', 'contraste'],
        action: { kind: 'toggle_theme', nextTheme },
        detail: {
          kind: 'simple',
          descriptionFr: 'Bascule immédiatement entre les jetons d’atelier sombre et clair.',
          descriptionEn: 'Immediately switches between dark and light workshop theme tokens.',
        },
      }),
    );

    const nextLocale: 'fr' | 'en' = locale === 'fr' ? 'en' : 'fr';
    items.push(
      makeItem({
        id: 'ui.toggle_locale',
        category: 'immediate_ui',
        locale,
        titleFr: `Basculer la langue vers ${nextLocale === 'en' ? 'English (EN)' : 'Français (FR)'}`,
        titleEn: `Switch language to ${nextLocale === 'en' ? 'English (EN)' : 'Français (FR)'}`,
        subtitleFr: `Langue actuelle : ${locale.toUpperCase()}`,
        subtitleEn: `Current language: ${locale.toUpperCase()}`,
        badgeFr: 'Action UI',
        badgeEn: 'UI Action',
        keywords: ['langue', 'language', 'francais', 'french', 'anglais', 'english', 'fr', 'en', 'locale'],
        action: { kind: 'toggle_locale', nextLocale },
        detail: {
          kind: 'simple',
          descriptionFr: 'Change la langue des libellés de l’interface opérateur.',
          descriptionEn: 'Switches the language of operator interface labels.',
        },
      }),
    );

    const nextExpertMode = !expertMode;
    items.push(
      makeItem({
        id: 'ui.toggle_mode',
        category: 'immediate_ui',
        locale,
        titleFr: `Passer en mode ${nextExpertMode ? 'Expert' : 'Guidé'}`,
        titleEn: `Switch to ${nextExpertMode ? 'Expert' : 'Guided'} mode`,
        subtitleFr: nextExpertMode
          ? 'Active les lectures détaillées bas niveau du contrôleur'
          : 'Revient à l’affichage progressif centré sur la tâche courante',
        subtitleEn: nextExpertMode
          ? 'Enables low-level detailed controller readouts'
          : 'Returns to progressive task-focused guided display',
        badgeFr: 'Action UI',
        badgeEn: 'UI Action',
        keywords: ['mode', 'guide', 'guided', 'expert', 'affichage', 'diagnostic', 'niveau'],
        action: { kind: 'toggle_mode', nextExpertMode },
        detail: {
          kind: 'simple',
          descriptionFr: nextExpertMode
            ? 'Dévoile les lectures bas niveau V2xx sans modifier le niveau d’autorité matérielle.'
            : 'Masque les détails bas niveau V2xx tout en conservant les mêmes gardes de sécurité.',
          descriptionEn: nextExpertMode
            ? 'Reveals low-level V2xx readouts without elevating hardware authority level.'
            : 'Hides low-level V2xx details while preserving all safety gates.',
        },
      }),
    );
  }

  return items;
}

function scoreItemMatch(item: PaletteItem, tokens: string[]): number {
  const titleFrNorm = normalizePaletteSearchText(item.titleFr);
  const titleEnNorm = normalizePaletteSearchText(item.titleEn);

  for (const token of tokens) {
    const cleanToken = token.replace(/[-_./:]/g, '');
    const matched =
      item.searchIndex.includes(token) ||
      (cleanToken.length > 0 && item.searchIndex.includes(cleanToken));
    if (!matched) {
      return -1;
    }
  }

  // Pondération légère : correspondance dans le titre FR ou EN prioritaire sur les synonymes.
  let score = 10;
  for (const token of tokens) {
    if (titleFrNorm.startsWith(token) || titleEnNorm.startsWith(token)) {
      score += 8;
    } else if (titleFrNorm.includes(token) || titleEnNorm.includes(token)) {
      score += 4;
    }
  }
  return score;
}

/** Filtre et classe les entrées de la palette selon une requête bilingue FR + EN. */
export function filterPaletteItems(items: PaletteItem[], rawQuery: string): PaletteItem[] {
  const normalized = normalizePaletteSearchText(rawQuery);
  if (!normalized) {
    return items;
  }
  const tokens = normalized.split(' ').filter((t) => t.length > 0);
  if (tokens.length === 0) {
    return items;
  }

  const scored: Array<{ item: PaletteItem; score: number; index: number }> = [];
  items.forEach((item, index) => {
    const score = scoreItemMatch(item, tokens);
    if (score >= 0) {
      scored.push({ item, score, index });
    }
  });

  scored.sort((a, b) => b.score - a.score || a.index - b.index);
  return scored.map((entry) => entry.item);
}

/** Raccourci combinant construction d'état et filtrage bilingue. */
export function queryCommandPalette(input: BuildPaletteInput, query: string): PaletteItem[] {
  return filterPaletteItems(buildPaletteItems(input), query);
}
