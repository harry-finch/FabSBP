// Typed IPC bridge client connecting the Svelte 5 desktop UI to the isolated
// `fabsbp-daemon` process over Tauri v2 commands -> local `0600` Unix NDJSON socket (`ADR-0001`).
//
// Strictly non-blocking when the ShopBot is powered off or unplugged, and degrades
// cleanly to browser mockup mode when running outside Tauri (`npm run dev`).

import { invoke } from '@tauri-apps/api/core';
import type {
  JobSetupOverrideDto,
  JobSetupRequirementsDto,
  JobSetupStateDto,
  MachineProfileDto,
  ProfileDocumentDto,
  ProfileSummaryDto,
  ProfileValidationDto,
  WorkflowSequenceKind,
  WorkflowSnapshotDto,
} from './profileTypes';

export type PlannedMoveKindDto = 'cut' | 'rapid' | 'pause';

export type SlowdownCauseDto =
  | 'none'
  | 'ramp'
  | 'axis_ceiling'
  | 'junction'
  | 'chaining_limit'
  | 'programmed_stop'
  | 'undetermined';

export type ContourModeDto =
  | { mode: 'legacy' }
  | { mode: 'exact_stop' }
  | { mode: 'blended'; max_deviation_mm: number };

export interface PreviewSegmentDto {
  x0: number;
  y0: number;
  z0: number;
  x1: number;
  y1: number;
  z1: number;
  is_rapid: boolean;
  event_index: number;
  source_line: number;
  kind: PlannedMoveKindDto;
  programmed_feed_mm_min: number | null;
  planned_feed_mm_min: number | null;
  programmed_rpm: number | null;
  slowdown_cause: SlowdownCauseDto;
}

export interface JobPreviewDto {
  source_file: string;
  source_path: string | null;
  compiler_version: string;
  total_events: number;
  declared_z_surface: 'stock_top' | 'spoilboard' | null;
  declared_safe_z_mm: number | null;
  declared_material_thickness_mm: number | null;
  bounds_min_mm: [number, number, number];
  bounds_max_mm: [number, number, number];
  planned_duration_s: number;
  cutting_distance_mm: number;
  rapid_distance_mm: number;
  feed_map_profile_id: string;
  feed_map_profile_revision: number;
  feed_map_override_pct: number;
  spindle_rpm_programmed: number | null;
  contour_mode: ContourModeDto;
  arc_chord_tolerance_mm: number;
  max_announced_deviation_mm: number;
  contour_warnings: string[];
  min_junction_feed_mm_min: number | null;
  segments: PreviewSegmentDto[];
}

export interface RuntimeEtaSnapshotDto {
  progress_pct: number;
  planned_total_s: number;
  elapsed_active_s: number;
  paused_s: number;
  remaining_planned_s: number;
  remaining_adjusted_s: number;
  feed_override_pct: number;
  calibration_factor: number;
  current_operation: string | null;
  next_operation: string | null;
}

export interface PreflightReportDto {
  passed: boolean;
  blockers: string[];
  warnings: string[];
}

export interface RecoveryCheckItemDto {
  code: string;
  label: string;
  required: boolean;
}

/** Exact serde representation of Rust `fabsbp_journal::ReentryStep` (`AUD-106`). */
export type ReentryStepDto =
  | 'VerifyAndRestoreModalState'
  | { RetractToSafeZ: { z_mm: number } }
  | { PositionXyAtSafeZ: { target: Point3MmDto } }
  | { RestartSpindleAndWait: { rpm: number } }
  | { ControlledPlungeToEntryZ: { z_mm: number } };

export interface RecoveryPlanDto {
  strategy: 'fast_resume' | 'guided_recovery';
  failure_class: string;
  last_confirmed_event: number | null;
  resume_from_event_index: number;
  resume_event_id: number;
  resume_source_line: number;
  reentry_steps: ReentryStepDto[];
  required_operator_checks: RecoveryCheckItemDto[];
  warnings: string[];
}

export interface Point3MmDto {
  x: number;
  y: number;
  z: number;
}

export interface EngineTelemetryDto {
  lifecycle: string;
  feed_override_pct: number;
  manual_jog_during_pause: boolean;
  reentry_verified: boolean;
  blocks_buffered_total: number;
  blocks_confirmed_total: number;
  spindle_rpm_confirmed: number | null;
  work_origin_machine_mm: Point3MmDto;
  eta: RuntimeEtaSnapshotDto | null;
}

export type OutputsDisarmStateDto =
  | 'confirmed_off'
  | 'active'
  | 'disarming'
  | 'unconfirmed_unknown';

export type WorkOriginProvenanceDto =
  | 'live_machine'
  | 'simulated'
  | 'legacy_unverified';

export interface WorkOriginPresetDto {
  id: string;
  name: string;
  source_file: string | null;
  machine_x_mm: number;
  machine_y_mm: number;
  preferred_z_surface: 'stock_top' | 'spoilboard' | null;
  saved_at_epoch_ms: number;
  note: string | null;
  provenance?: WorkOriginProvenanceDto;
  profile_id?: string | null;
  profile_revision?: number | null;
}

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

export interface RemoteConnectedClientDto {
  client_id: string;
  device_label: string;
  connected_at_epoch_ms: number;
  last_seen_epoch_ms: number;
}

export interface RemoteSessionStatusDto {
  active: boolean;
  listen_port: number | null;
  listen_urls: string[];
  started_at_epoch_ms: number | null;
  expires_at_epoch_ms: number | null;
  remaining_secs: number;
  locale: string;
  display_units: string;
  tls_ca_fingerprint_sha256: string | null;
  tls_leaf_fingerprint_sha256: string | null;
  connected_client: RemoteConnectedClientDto | null;
  active_controller: 'desktop' | 'mobile';
}

export interface DaemonSnapshotDto {
  protocol_version: number;
  daemon_pid: number;
  uptime_ms: number;
  authority: string;
  transport_name: string;
  live_mode: boolean;
  live_dry_run_unlocked: boolean;
  live_spindle_unlocked?: boolean;
  live_outputs_disarm_state?: OutputsDisarmStateDto;
  live_inhibited_outputs: number;
  position_provenance: 'unknown' | 'simulated' | 'queue_projected' | 'controller_st50';
  live_moving: boolean;
  live_last_error: string | null;
  live_active_operation: string | null;
  live_plate_reminder: boolean;
  live_homing_repeatability_mm: [number, number] | null;
  live_z_probe_repeatability_mm: number | null;
  v2xx_usb_present: boolean;
  spindle_usb_present: boolean;
  blur_stop_count: number;
  heartbeat_count: number;
  dust_active: boolean;
  completed_event_index: number;
  has_job_preview: boolean;
  preview_revision?: number;
  active_profile_id: string;
  active_profile_name: string;
  active_profile_revision: number;
  active_profile_lifecycle: string;
  active_profile_placeholder_count: number;
  active_profile_is_fallback: boolean;
  active_job_override: JobSetupOverrideDto | null;
  resolved_requirements: JobSetupRequirementsDto;
  workflow: WorkflowSnapshotDto;
  controller_state: {
    connection: string;
    firmware_version: string | null;
    reported_position_mm: Point3MmDto | null;
    reported_inputs: Record<string, boolean>;
    reported_outputs: Record<string, boolean>;
    buffer_depth: number | null;
  };
  machine_state: {
    homed_axes: Record<string, unknown>;
    xy_work_origin_trust: unknown;
    x_work_origin_trust?: unknown;
    y_work_origin_trust?: unknown;
    z_reference_trust: unknown;
    z_reference_surface: 'stock_top' | 'spoilboard' | null;
    tool_confirmed: boolean;
    fixture_confirmed: boolean;
  };
  job_setup_state: JobSetupStateDto;
  execution_state: {
    lifecycle: string;
    last_confirmed_event: number | null;
    total_events: number;
  };
  engine_telemetry: EngineTelemetryDto | null;
  preflight: PreflightReportDto | null;
  recovery_plan: RecoveryPlanDto | null;
  recovery_refusal_reason?: string | null;
  recovery_journal_file?: string | null;
  work_origin_presets?: WorkOriginPresetDto[];
  work_origin_store_error?: string | null;
  v2xx_diagnostics?: V2xxDiagnosticSnapshotDto;
  remote_control?: RemoteSessionStatusDto;
}

export interface WorkshopFixtureInfo {
  name: string;
  path: string;
}

export type DaemonLinkState = 'browser_mockup' | 'connecting' | 'connected' | 'disconnected';

interface DaemonResponseEnvelope {
  kind: string;
  data?: unknown;
}

function detectTauriRuntime(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

class DaemonClientStore {
  readonly isTauri: boolean = detectTauriRuntime();
  linkState = $state<DaemonLinkState>(detectTauriRuntime() ? 'connecting' : 'browser_mockup');
  snapshot = $state.raw<DaemonSnapshotDto | null>(null);
  preview = $state.raw<JobPreviewDto | null>(null);
  workshopFixtures = $state.raw<WorkshopFixtureInfo[]>([]);
  lastError = $state<string | null>(null);

  private pollTimer: ReturnType<typeof setInterval> | null = null;
  private stepTimer: ReturnType<typeof setInterval> | null = null;
  private stepInFlight = false;
  private lastPreviewRevision = 0;
  private onSnapshotCallback: ((snap: DaemonSnapshotDto, preview: JobPreviewDto | null) => void) | null = null;

  get daemonPid(): number | null {
    return this.snapshot?.daemon_pid ?? null;
  }

  get v2xxOnline(): boolean {
    return this.snapshot?.v2xx_usb_present ?? false;
  }

  get spindleOnline(): boolean {
    return this.snapshot?.spindle_usb_present ?? false;
  }

  startPolling(onSnapshot?: (snap: DaemonSnapshotDto, preview: JobPreviewDto | null) => void): () => void {
    this.onSnapshotCallback = onSnapshot ?? null;
    if (!this.isTauri) {
      this.linkState = 'browser_mockup';
      return () => {};
    }

    void this.loadFixtures();
    void this.refresh(true);

    this.pollTimer = setInterval(() => {
      void this.refresh(false);
    }, 1500);

    // Smoothly advance simulated M8 execution when Running, OR poll live V2xx ST50 at ~12 Hz when connected.
    this.stepTimer = setInterval(() => {
      if (this.snapshot?.live_mode) {
        if (!this.stepInFlight) {
          this.stepInFlight = true;
          void this.refresh(false).finally(() => {
            this.stepInFlight = false;
          });
        }
        return;
      }
      if (this.snapshot?.execution_state.lifecycle === 'Running' && !this.stepInFlight) {
        void this.tickSimulationStep();
      }
    }, 80);

    return () => {
      if (this.pollTimer !== null) {
        clearInterval(this.pollTimer);
        this.pollTimer = null;
      }
      if (this.stepTimer !== null) {
        clearInterval(this.stepTimer);
        this.stepTimer = null;
      }
      this.onSnapshotCallback = null;
    };
  }

  private async loadFixtures(): Promise<void> {
    try {
      this.workshopFixtures = await invoke<WorkshopFixtureInfo[]>('list_workshop_fixtures');
    } catch {
      this.workshopFixtures = [];
    }
  }

  private emitSync() {
    if (this.snapshot && this.onSnapshotCallback) {
      this.onSnapshotCallback(this.snapshot, this.preview);
    }
  }

  async refresh(fetchPreviewIfMissing = false): Promise<void> {
    if (!this.isTauri) return;
    try {
      const snap = await invoke<DaemonSnapshotDto>('daemon_snapshot');
      this.snapshot = snap;
      this.linkState = 'connected';
      this.lastError = null;
      const rev = snap.preview_revision ?? 0;
      if (snap.has_job_preview && (fetchPreviewIfMissing || !this.preview || rev !== this.lastPreviewRevision)) {
        const prev = await invoke<JobPreviewDto | null>('daemon_get_preview');
        if (prev) {
          this.preview = prev;
          this.lastPreviewRevision = rev;
        }
      }
      this.emitSync();
      void invoke('daemon_heartbeat').catch(() => {});
    } catch (err) {
      this.linkState = 'disconnected';
      this.lastError = err instanceof Error ? err.message : String(err);
    }
  }

  async pickSbpFile(): Promise<string | null> {
    if (!this.isTauri) return null;
    return await invoke<string | null>('pick_sbp_file');
  }

  async loadSbpPath(path: string): Promise<JobPreviewDto> {
    const resp = await invoke<DaemonResponseEnvelope>('daemon_request', {
      payload: { kind: 'load_sbp_file', path },
    });
    if (resp.kind === 'job_loaded' && resp.data && typeof resp.data === 'object') {
      const payload = resp.data as { snapshot: DaemonSnapshotDto; preview: JobPreviewDto };
      this.snapshot = payload.snapshot;
      this.preview = payload.preview;
      this.lastPreviewRevision = payload.snapshot.preview_revision ?? 0;
      this.linkState = 'connected';
      this.lastError = null;
      this.emitSync();
      return payload.preview;
    }
    throw new Error('Réponse IPC inattendue lors du chargement .sbp');
  }

  async sendAction(payload: Record<string, unknown>): Promise<DaemonSnapshotDto> {
    const resp = await invoke<DaemonResponseEnvelope>('daemon_request', { payload });
    if (resp.kind === 'snapshot' && resp.data) {
      const snap = resp.data as DaemonSnapshotDto;
      this.snapshot = snap;
      this.linkState = 'connected';
      this.lastError = null;
      const rev = snap.preview_revision ?? 0;
      if (snap.has_job_preview && (!this.preview || rev !== this.lastPreviewRevision)) {
        const prev = await invoke<JobPreviewDto | null>('daemon_get_preview').catch(() => null);
        if (prev) {
          this.preview = prev;
          this.lastPreviewRevision = rev;
        }
      }
      this.emitSync();
      return this.snapshot;
    }
    await this.refresh(false);
    if (!this.snapshot) {
      throw new Error('Démon injoignable');
    }
    return this.snapshot;
  }

  private async tickSimulationStep(): Promise<void> {
    this.stepInFlight = true;
    try {
      await this.sendAction({ kind: 'sim_step_batch', max_events: 16 });
    } catch (err) {
      this.lastError = err instanceof Error ? err.message : String(err);
      await this.refresh(false);
    } finally {
      this.stepInFlight = false;
    }
  }

  async notifyWindowBlur(): Promise<void> {
    if (!this.isTauri) return;
    try {
      await invoke('daemon_window_blur');
      await this.refresh(false);
    } catch {
      // Non-fatal if daemon is restarting; UI local jog already stopped.
    }
  }

  async connectLiveManual(): Promise<DaemonSnapshotDto> {
    return await this.sendAction({ kind: 'live_connect_manual' });
  }

  async disconnectLive(): Promise<DaemonSnapshotDto> {
    return await this.sendAction({ kind: 'live_disconnect' });
  }

  async setLiveDryRunUnlocked(unlocked: boolean): Promise<DaemonSnapshotDto> {
    return await this.sendAction({ kind: 'live_set_dry_run_unlocked', unlocked });
  }

  async startLiveContinuousJog(
    axis: 'x' | 'y' | 'z',
    dir: 1 | -1,
    speedMmS?: number
  ): Promise<{ leaseId: number; snapshot: DaemonSnapshotDto }> {
    const resp = await invoke<DaemonResponseEnvelope>('daemon_request', {
      payload: {
        kind: 'live_start_continuous_jog',
        axis,
        dir,
        speed_mm_s: speedMmS ?? null,
      },
    });
    if (resp.kind === 'jog_lease_started' && resp.data && typeof resp.data === 'object') {
      const payload = resp.data as { lease_id: number; snapshot: DaemonSnapshotDto };
      this.snapshot = payload.snapshot;
      return { leaseId: payload.lease_id, snapshot: payload.snapshot };
    }
    throw new Error('Réponse IPC inattendue lors du démarrage du jog continu');
  }

  async renewLiveContinuousJog(leaseId: number): Promise<DaemonSnapshotDto> {
    return await this.sendAction({
      kind: 'live_renew_continuous_jog',
      lease_id: leaseId,
    });
  }

  async stopLiveMotion(): Promise<DaemonSnapshotDto> {
    return await this.sendAction({ kind: 'live_stop_motion' });
  }

  async listProfiles(): Promise<ProfileSummaryDto[]> {
    const resp = await invoke<DaemonResponseEnvelope>('daemon_request', {
      payload: { kind: 'list_profiles' },
    });
    if (resp.kind === 'profile_list' && Array.isArray(resp.data)) {
      return resp.data as ProfileSummaryDto[];
    }
    throw new Error('Réponse IPC inattendue lors du listage des profils');
  }

  async getActiveProfile(): Promise<ProfileDocumentDto> {
    const resp = await invoke<DaemonResponseEnvelope>('daemon_request', {
      payload: { kind: 'get_active_profile' },
    });
    if (resp.kind === 'profile_document' && resp.data) {
      return resp.data as ProfileDocumentDto;
    }
    throw new Error('Réponse IPC inattendue lors de la lecture du profil actif');
  }

  async loadProfile(path: string): Promise<ProfileDocumentDto> {
    const resp = await invoke<DaemonResponseEnvelope>('daemon_request', {
      payload: { kind: 'load_profile', path },
    });
    if (resp.kind === 'profile_document' && resp.data) {
      return resp.data as ProfileDocumentDto;
    }
    throw new Error('Réponse IPC inattendue lors de la lecture du profil');
  }

  async selectProfile(path: string): Promise<ProfileDocumentDto> {
    const resp = await invoke<DaemonResponseEnvelope>('daemon_request', {
      payload: { kind: 'select_profile', path },
    });
    if (resp.kind === 'profile_selected' && resp.data && typeof resp.data === 'object') {
      const data = resp.data as { snapshot: DaemonSnapshotDto; document: ProfileDocumentDto };
      this.snapshot = data.snapshot;
      this.emitSync();
      return data.document;
    }
    throw new Error('Réponse IPC inattendue lors de la sélection du profil');
  }

  async validateProfile(profile: MachineProfileDto): Promise<ProfileValidationDto> {
    const resp = await invoke<DaemonResponseEnvelope>('daemon_request', {
      payload: { kind: 'validate_profile', profile },
    });
    if (resp.kind === 'profile_validation' && resp.data) {
      return resp.data as ProfileValidationDto;
    }
    throw new Error('Réponse IPC inattendue lors de la validation du profil');
  }

  async saveProfile(
    profile: MachineProfileDto,
    createNew: boolean,
    activate: boolean,
  ): Promise<
    | { ok: true; document: ProfileDocumentDto; list: ProfileSummaryDto[] }
    | { ok: false; validation: ProfileValidationDto; message: string }
  > {
    const resp = await invoke<DaemonResponseEnvelope>('daemon_request', {
      payload: { kind: 'save_profile', profile, create_new: createNew, activate },
    });
    if (resp.kind === 'profile_saved' && resp.data && typeof resp.data === 'object') {
      const data = resp.data as {
        snapshot: DaemonSnapshotDto;
        document: ProfileDocumentDto;
        list: ProfileSummaryDto[];
      };
      this.snapshot = data.snapshot;
      this.emitSync();
      return { ok: true, document: data.document, list: data.list };
    }
    if (resp.kind === 'profile_validation_error' && resp.data && typeof resp.data === 'object') {
      const data = resp.data as { validation: ProfileValidationDto; message: string };
      return { ok: false, validation: data.validation, message: data.message };
    }
    throw new Error('Réponse IPC inattendue lors de l’enregistrement du profil');
  }

  async setJobOverride(jobOverride: JobSetupOverrideDto | null): Promise<DaemonSnapshotDto> {
    return await this.sendAction({ kind: 'set_job_override', job_override: jobOverride });
  }

  async runWorkflowStep(sequence: WorkflowSequenceKind, stepIndex: number): Promise<DaemonSnapshotDto> {
    return await this.sendAction({
      kind: 'run_workflow_step',
      sequence,
      step_index: stepIndex,
    });
  }

  async runPostJobSequence(): Promise<DaemonSnapshotDto> {
    return await this.sendAction({ kind: 'run_post_job_sequence' });
  }

  async triggerToolChange(): Promise<DaemonSnapshotDto> {
    return await this.sendAction({ kind: 'trigger_tool_change' });
  }

  async goToToolChange(): Promise<DaemonSnapshotDto> {
    return await this.sendAction({ kind: 'sim_go_to_tool_change' });
  }

  async listRemoteAddresses(): Promise<string[]> {
    const reply = await invoke<DaemonResponseEnvelope>('daemon_request', { payload: { kind: 'remote_list_addresses' } });
    if (reply.kind !== 'remote_addresses') throw new Error('Remote network addresses unavailable');
    return (reply.data as { addresses: string[] }).addresses;
  }

  async startRemoteSession(
    ttlSecs: number,
    locale: string,
    displayUnits: string,
    address?: string,
  ): Promise<{ status: RemoteSessionStatusDto; oneTimePassword: string; snapshot: DaemonSnapshotDto }> {
    const resp = await invoke<DaemonResponseEnvelope>('daemon_request', {
      payload: {
        kind: 'remote_start_session',
        ttl_secs: ttlSecs,
        locale,
        display_units: displayUnits,
        bind_loopback_only: false,
        bind_address: address,
      },
    });
    if (resp.kind === 'remote_session_started' && resp.data && typeof resp.data === 'object') {
      const data = resp.data as {
        status: RemoteSessionStatusDto;
        one_time_password: string;
        snapshot: DaemonSnapshotDto;
      };
      this.snapshot = data.snapshot;
      this.emitSync();
      return {
        status: data.status,
        oneTimePassword: data.one_time_password,
        snapshot: data.snapshot,
      };
    }
    throw new Error('Réponse IPC inattendue à l’ouverture de la session mobile');
  }

  async stopRemoteSession(): Promise<DaemonSnapshotDto> {
    return await this.sendAction({ kind: 'remote_stop_session' });
  }

  async revokeRemoteClient(): Promise<DaemonSnapshotDto> {
    return await this.sendAction({ kind: 'remote_revoke_client' });
  }

  async exportRemoteCaCert(): Promise<{ pem: string; fingerprintSha256: string }> {
    const resp = await invoke<DaemonResponseEnvelope>('daemon_request', {
      payload: { kind: 'remote_export_ca_cert' },
    });
    if (resp.kind === 'remote_ca_certificate' && resp.data && typeof resp.data === 'object') {
      const data = resp.data as { pem: string; fingerprint_sha256: string };
      return { pem: data.pem, fingerprintSha256: data.fingerprint_sha256 };
    }
    throw new Error('Réponse IPC inattendue lors de l’export du certificat CA');
  }

  async updateRemotePreferences(locale: string, displayUnits: string): Promise<void> {
    if (!this.isTauri) return;
    await this.sendAction({
      kind: 'remote_update_preferences',
      locale,
      display_units: displayUnits,
    });
  }
}

export const daemon = new DaemonClientStore();
