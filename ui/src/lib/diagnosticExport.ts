// Construction et assainissement du rapport JSON local de diagnostic V2xx (`R-028`).
// Module pur TypeScript sans dépendance DOM ni exécution d'échange USB supplémentaire :
// il reformate uniquement le dernier instantané déjà observé par le démon/pilote,
// signale explicitement l'âge ou l'absence de chaque lecture sans jamais inventer de valeur,
// et exclut tout secret de session ainsi que tout chemin personnel.

export const STALE_DIAGNOSTIC_THRESHOLD_MS = 5000;

/** Structure compatible avec `V2xxDiagnosticSnapshotDto` de `daemonClient.svelte.ts`. */
export interface V2xxDiagnosticSnapshotDto {
  source_mode: string;
  st50_raw_hex: string | null;
  st50_observed_epoch_ms: number | null;
  st50_firmware_version: number | null;
  st50_inputs_low: number | null;
  st50_inputs_high: number | null;
  st50_outputs_low: number | null;
  st50_axis_steps: [number, number, number] | null;
  st50_stream_summary: [number, number, number] | null;
  st50_analog_raw: [number, number] | null;
  st50_total_steps_mod65536: number | null;
  com7_rpm_setpoint: number | null;
  com7_source: string | null;
  com7_observed_epoch_ms: number | null;
  buffer_capacity_slots: number;
  buffer_free_slots: number | null;
  buffer_occupied_slots: number | null;
  buffer_source: string | null;
  buffer_observed_epoch_ms: number | null;
  blocks_buffered_total: number;
  blocks_confirmed_total: number;
}

export interface DiagnosticCoordinatesPoint {
  x: number | null;
  y: number | null;
  z: number | null;
}

export interface DiagnosticAlarmInput {
  id?: string | null;
  code?: string | null;
  title?: string;
  message?: string;
  reason?: string | null;
  severity?: string;
}

export interface DiagnosticExportInput {
  /** Mode machine réel (`true` -> `'live_machine'`, `false` -> `'simulation'`). */
  liveMode?: boolean;
  /** Alternative explicite à `liveMode`. */
  mode?: 'live_machine' | 'simulation';
  /** Horodatage de référence en ms epoch (par défaut `Date.now()`). */
  nowEpochMs?: number;
  /** Seuil de péremption en ms (par défaut `5000` : `stale` si `age_ms > 5000`). */
  staleThresholdMs?: number;
  /** État de connexion contrôleur / démon. */
  connection:
    | string
    | {
        controller: string;
        daemonLink?: string | null;
        v2xxUsbPresent?: boolean | null;
        spindleUsbPresent?: boolean | null;
      };
  /** Lien IPC démon optionnel si `connection` est passé sous forme de chaîne. */
  daemonLink?: string | null;
  v2xxUsbPresent?: boolean | null;
  spindleUsbPresent?: boolean | null;
  /** Niveau d'autorité matérielle courant (ex. `LEVEL 0`, `LEVEL 6`). */
  authority: string;
  /** Coordonnées Travail et Machine avec unités et provenance explicites. */
  coordinates: {
    units: 'mm' | 'in' | string;
    provenance: string;
    work: DiagnosticCoordinatesPoint;
    machine: DiagnosticCoordinatesPoint;
  };
  /** Alarmes et blocages actifs (chaînes ou objets détaillés). */
  activeAlarms?: Array<string | DiagnosticAlarmInput>;
  /** Instantané diagnostic V2xx du démon (absent ou partiel si non observé). */
  v2xx?: V2xxDiagnosticSnapshotDto | null;
  /** Métadonnées additionnelles optionnelles (filtrées contre secrets et chemins personnels). */
  context?: Record<string, unknown>;
}

export interface ObservationTimingMeta {
  available: boolean;
  source: string | null;
  observed_at_iso: string | null;
  age_ms: number | null;
  stale: boolean;
}

export interface St50DecodedReport {
  firmware_version: number | null;
  inputs_low: number | null;
  inputs_high: number | null;
  outputs_low: number | null;
  axis_steps: [number, number, number] | null;
  stream_summary: [number, number, number] | null;
  analog_raw: [number, number] | null;
  total_steps_mod65536: number | null;
}

export interface DiagnosticReport {
  schema_version: 1;
  mode: 'live_machine' | 'simulation';
  exported_at_iso: string;
  connection: {
    controller: string;
    daemon_link: string | null;
    v2xx_usb_present: boolean | null;
    spindle_usb_present: boolean | null;
  };
  authority_level: string;
  coordinates: {
    units: string;
    provenance: string;
    work: DiagnosticCoordinatesPoint;
    machine: DiagnosticCoordinatesPoint;
  };
  active_alarms: Array<{
    id: string | null;
    title: string;
    detail: string | null;
    severity: string;
  }>;
  st50: ObservationTimingMeta & {
    raw_hex: string | null;
    decoded: St50DecodedReport | null;
  };
  com7_spindle_setpoint: ObservationTimingMeta & {
    setpoint_readback_not_measured_rotation: true;
    readback_notice: string;
    rpm_setpoint: number | null;
  };
  motion_buffer_8_slots: ObservationTimingMeta & {
    capacity_slots: number;
    occupied_slots: number | null;
    free_slots: number | null;
    blocks_buffered_total: number | null;
    blocks_confirmed_total: number | null;
  };
  context?: Record<string, unknown>;
}

const SECRET_KEY_PATTERN = /(password|one_time_password|token|cookie|csrf|secret|authorization)/i;

const INLINE_SECRET_PATTERN =
  /\b(one_time_password|password|token|cookie|csrf)\s*([:=])\s*([^\s&"',;}\]]+)/gi;

/**
 * Masque tout chemin personnel macOS (`/Users/<nom>/...`), Linux (`/home/<nom>/...`),
 * Windows (`C:\Users\<nom>\...` ou `C:/Users/<nom>/...`) ainsi que les dossiers temporaires
 * Darwin (`/private/var/folders/...`, `/var/folders/...`) par `<USER_HOME>/...` ou `<TEMP>/...`.
 */
export function sanitizePersonalPaths(text: string): string {
  if (!text) return text;

  let out = text;

  // Dossiers temporaires macOS : /private/var/folders/<b1>/<b2>/T/... ou /var/folders/<b1>/...
  out = out.replace(
    /(?:\/private)?\/var\/folders\/[^/\s"':;,)}\]]+(?:\/[^/\s"':;,)}\]]+)?(?:\/[TCZ0])?(?=\/|[\s"':;,)}\]]|$)/g,
    '<TEMP>',
  );

  // Chemins personnels Windows : C:\Users\<nom (avec espaces éventuels)>\... ou C:\Users\<nom>
  out = out.replace(
    /[A-Za-z]:[\\/]+Users[\\/]+(?:[^\\/\r\n"':;,)}\]]+[\\/]+)+[^\\/\s"':;,)}\]]+|([A-Za-z]:[\\/]+Users[\\/]+[^\\/\s"':;,)}\]]+)/g,
    (match) => {
      const normalized = match.replace(/\\/g, '/').replace(/\/+/g, '/');
      const rest = normalized.replace(/^[A-Za-z]:\/Users\/[^/]+/, '');
      return `<USER_HOME>${rest}`;
    },
  );

  // Chemins personnels macOS / Linux : /Users/<nom (avec espaces éventuels)>/... ou /Users/<nom>
  out = out.replace(
    /\/(?:Users|home)\/[^/\r\n"':;,)}\]]+(?=\/)|\/(?:Users|home)\/[^/\s"':;,)}\]]+(?=[\s"':;,)}\]]|$)/g,
    '<USER_HOME>',
  );

  // Filet de sécurité : masque d'éventuels paramètres secrets en ligne (`token=...`, `password=...`).
  out = out.replace(INLINE_SECRET_PATTERN, '$1$2<REDACTED>');

  return out;
}

/** Supprime récursivement toute clé secrète et assainit toutes les chaînes de caractères. */
export function sanitizeDiagnosticValue<T>(value: T): T {
  if (typeof value === 'string') {
    return sanitizePersonalPaths(value) as unknown as T;
  }
  if (Array.isArray(value)) {
    return value.map((item) => sanitizeDiagnosticValue(item)) as unknown as T;
  }
  if (value !== null && typeof value === 'object') {
    const cleanObj: Record<string, unknown> = {};
    for (const [key, entry] of Object.entries(value as Record<string, unknown>)) {
      if (SECRET_KEY_PATTERN.test(key)) {
        continue;
      }
      cleanObj[key] = sanitizeDiagnosticValue(entry);
    }
    return cleanObj as T;
  }
  return value;
}

function finiteOrNull(value: number | null | undefined): number | null {
  return typeof value === 'number' && Number.isFinite(value) ? value : null;
}

function scaleCoordFromMm(valueMm: number | null | undefined, units: string): number | null {
  const v = finiteOrNull(valueMm);
  if (v === null) return null;
  if (units.trim().toLowerCase() === 'in') {
    return Number((v / 25.4).toFixed(5));
  }
  return Number(v.toFixed(4));
}

function computeObservationMeta(
  available: boolean,
  source: string | null | undefined,
  observedEpochMs: number | null | undefined,
  nowMs: number,
  staleThresholdMs: number,
): ObservationTimingMeta {
  const validObserved = finiteOrNull(observedEpochMs);
  const ageMs = validObserved !== null ? Math.max(0, Math.round(nowMs - validObserved)) : null;
  const observedAtIso = validObserved !== null ? new Date(validObserved).toISOString() : null;
  const stale = ageMs !== null ? ageMs > staleThresholdMs : false;

  return {
    available,
    source: source ? sanitizePersonalPaths(source) : null,
    observed_at_iso: observedAtIso,
    age_ms: ageMs,
    stale,
  };
}

function normalizeAlarm(
  alarm: string | DiagnosticAlarmInput,
  index: number,
): { id: string | null; title: string; detail: string | null; severity: string } {
  if (typeof alarm === 'string') {
    const clean = sanitizePersonalPaths(alarm.trim());
    return {
      id: `alarm_${index + 1}`,
      title: clean,
      detail: clean,
      severity: 'alarm',
    };
  }
  const rawTitle = alarm.title ?? alarm.message ?? alarm.reason ?? `Alarme ${index + 1}`;
  const rawDetail = alarm.reason ?? alarm.message ?? null;
  return {
    id: alarm.id ?? alarm.code ?? null,
    title: sanitizePersonalPaths(rawTitle),
    detail: rawDetail ? sanitizePersonalPaths(rawDetail) : null,
    severity: sanitizePersonalPaths(alarm.severity ?? 'alarm'),
  };
}

/**
 * Construit le rapport JSON local assaini (`{ report, json }`) à partir des seules observations
 * disponibles dans le poste, sans inventer aucune valeur manquante.
 */
export function buildDiagnosticReportJson(input: DiagnosticExportInput): {
  report: DiagnosticReport;
  json: string;
} {
  const nowMs = finiteOrNull(input.nowEpochMs) ?? Date.now();
  const staleThresholdMs = finiteOrNull(input.staleThresholdMs) ?? STALE_DIAGNOSTIC_THRESHOLD_MS;
  const mode: 'live_machine' | 'simulation' =
    input.mode ?? (input.liveMode ? 'live_machine' : 'simulation');

  const connObj =
    typeof input.connection === 'string'
      ? {
          controller: sanitizePersonalPaths(input.connection),
          daemon_link: input.daemonLink ? sanitizePersonalPaths(input.daemonLink) : null,
          v2xx_usb_present: input.v2xxUsbPresent ?? null,
          spindle_usb_present: input.spindleUsbPresent ?? null,
        }
      : {
          controller: sanitizePersonalPaths(input.connection.controller),
          daemon_link: input.connection.daemonLink
            ? sanitizePersonalPaths(input.connection.daemonLink)
            : null,
          v2xx_usb_present: input.connection.v2xxUsbPresent ?? null,
          spindle_usb_present: input.connection.spindleUsbPresent ?? null,
        };

  const v2xx = input.v2xx ?? null;

  // 1. Trame ST50 (50 octets) : disponible uniquement si réellement observée.
  const hasSt50Raw = Boolean(v2xx?.st50_raw_hex && v2xx.st50_raw_hex.trim().length > 0);
  const st50Available = Boolean(v2xx && (hasSt50Raw || v2xx.st50_observed_epoch_ms !== null));
  const st50Meta = computeObservationMeta(
    st50Available,
    v2xx?.source_mode ?? null,
    st50Available ? v2xx?.st50_observed_epoch_ms : null,
    nowMs,
    staleThresholdMs,
  );
  const st50Decoded: St50DecodedReport | null = st50Available && v2xx
    ? {
        firmware_version: finiteOrNull(v2xx.st50_firmware_version),
        inputs_low: finiteOrNull(v2xx.st50_inputs_low),
        inputs_high: finiteOrNull(v2xx.st50_inputs_high),
        outputs_low: finiteOrNull(v2xx.st50_outputs_low),
        axis_steps: Array.isArray(v2xx.st50_axis_steps) && v2xx.st50_axis_steps.length === 3
          ? [
              v2xx.st50_axis_steps[0],
              v2xx.st50_axis_steps[1],
              v2xx.st50_axis_steps[2],
            ]
          : null,
        stream_summary:
          Array.isArray(v2xx.st50_stream_summary) && v2xx.st50_stream_summary.length === 3
            ? [
                v2xx.st50_stream_summary[0],
                v2xx.st50_stream_summary[1],
                v2xx.st50_stream_summary[2],
              ]
            : null,
        analog_raw:
          Array.isArray(v2xx.st50_analog_raw) && v2xx.st50_analog_raw.length === 2
            ? [v2xx.st50_analog_raw[0], v2xx.st50_analog_raw[1]]
            : null,
        total_steps_mod65536: finiteOrNull(v2xx.st50_total_steps_mod65536),
      }
    : null;

  // 2. Consigne COM7 (toujours qualifiée comme consigne relue, non rotation mesurée).
  const com7Available = Boolean(
    v2xx && (finiteOrNull(v2xx.com7_rpm_setpoint) !== null || v2xx.com7_observed_epoch_ms !== null),
  );
  const com7Meta = computeObservationMeta(
    com7Available,
    v2xx?.com7_source ?? null,
    com7Available ? v2xx?.com7_observed_epoch_ms : null,
    nowMs,
    staleThresholdMs,
  );

  // 3. Tampon de mouvement (8 emplacements V2xx).
  const bufferAvailable = Boolean(
    v2xx &&
      (finiteOrNull(v2xx.buffer_occupied_slots) !== null ||
        finiteOrNull(v2xx.buffer_free_slots) !== null ||
        v2xx.buffer_observed_epoch_ms !== null),
  );
  const bufferMeta = computeObservationMeta(
    bufferAvailable,
    v2xx?.buffer_source ?? null,
    bufferAvailable ? v2xx?.buffer_observed_epoch_ms : null,
    nowMs,
    staleThresholdMs,
  );

  const rawReport: DiagnosticReport = {
    schema_version: 1,
    mode,
    exported_at_iso: new Date(nowMs).toISOString(),
    connection: connObj,
    authority_level: sanitizePersonalPaths(input.authority),
    coordinates: {
      units: sanitizePersonalPaths(input.coordinates.units),
      provenance: sanitizePersonalPaths(input.coordinates.provenance),
      work: {
        x: scaleCoordFromMm(input.coordinates.work.x, input.coordinates.units),
        y: scaleCoordFromMm(input.coordinates.work.y, input.coordinates.units),
        z: scaleCoordFromMm(input.coordinates.work.z, input.coordinates.units),
      },
      machine: {
        x: scaleCoordFromMm(input.coordinates.machine.x, input.coordinates.units),
        y: scaleCoordFromMm(input.coordinates.machine.y, input.coordinates.units),
        z: scaleCoordFromMm(input.coordinates.machine.z, input.coordinates.units),
      },
    },
    active_alarms: (input.activeAlarms ?? []).map((alarm, idx) => normalizeAlarm(alarm, idx)),
    st50: {
      ...st50Meta,
      raw_hex: st50Available && hasSt50Raw ? sanitizePersonalPaths(v2xx!.st50_raw_hex!) : null,
      decoded: st50Decoded,
    },
    com7_spindle_setpoint: {
      ...com7Meta,
      setpoint_readback_not_measured_rotation: true,
      readback_notice: 'Consigne COM7 relue — rotation physique non mesurée',
      rpm_setpoint: com7Available ? finiteOrNull(v2xx?.com7_rpm_setpoint) : null,
    },
    motion_buffer_8_slots: {
      ...bufferMeta,
      capacity_slots: finiteOrNull(v2xx?.buffer_capacity_slots) ?? 8,
      occupied_slots: bufferAvailable ? finiteOrNull(v2xx?.buffer_occupied_slots) : null,
      free_slots: bufferAvailable ? finiteOrNull(v2xx?.buffer_free_slots) : null,
      blocks_buffered_total: bufferAvailable ? finiteOrNull(v2xx?.blocks_buffered_total) : null,
      blocks_confirmed_total: bufferAvailable ? finiteOrNull(v2xx?.blocks_confirmed_total) : null,
    },
  };

  if (input.context && Object.keys(input.context).length > 0) {
    rawReport.context = sanitizeDiagnosticValue(input.context);
  }

  const report = sanitizeDiagnosticValue(rawReport);
  const json = JSON.stringify(report, null, 2);

  return { report, json };
}
