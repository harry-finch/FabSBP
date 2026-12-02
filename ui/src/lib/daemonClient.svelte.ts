// Typed IPC bridge client connecting the Svelte 5 desktop UI to the isolated
// `fabsbp-daemon` process over Tauri v2 commands -> local `0600` Unix NDJSON socket (`ADR-0001`).
//
// Strictly non-blocking when the ShopBot is powered off or unplugged, and degrades
// cleanly to browser mockup mode when running outside Tauri (`npm run dev`).

import { invoke } from '@tauri-apps/api/core';

export interface DaemonSnapshotDto {
  protocol_version: number;
  daemon_pid: number;
  uptime_ms: number;
  authority: string;
  transport_name: string;
  v2xx_usb_present: boolean;
  spindle_usb_present: boolean;
  blur_stop_count: number;
  heartbeat_count: number;
  controller_state: {
    connection: string;
    firmware_version: string | null;
    buffer_depth: number | null;
  };
  execution_state: {
    lifecycle: string;
    total_events: number;
  };
}

export type DaemonLinkState = 'browser_mockup' | 'connecting' | 'connected' | 'disconnected';

function detectTauriRuntime(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

class DaemonClientStore {
  readonly isTauri: boolean = detectTauriRuntime();
  linkState = $state<DaemonLinkState>(detectTauriRuntime() ? 'connecting' : 'browser_mockup');
  snapshot = $state.raw<DaemonSnapshotDto | null>(null);
  lastError = $state<string | null>(null);

  private timer: ReturnType<typeof setInterval> | null = null;

  get daemonPid(): number | null {
    return this.snapshot?.daemon_pid ?? null;
  }

  get v2xxOnline(): boolean {
    return this.snapshot?.v2xx_usb_present ?? false;
  }

  get spindleOnline(): boolean {
    return this.snapshot?.spindle_usb_present ?? false;
  }

  startPolling(): () => void {
    if (!this.isTauri) {
      this.linkState = 'browser_mockup';
      return () => {};
    }
    void this.refresh();
    this.timer = setInterval(() => {
      void this.refresh();
    }, 2000);
    return () => {
      if (this.timer !== null) {
        clearInterval(this.timer);
        this.timer = null;
      }
    };
  }

  async refresh(): Promise<void> {
    if (!this.isTauri) return;
    try {
      const snap = await invoke<DaemonSnapshotDto>('daemon_snapshot');
      this.snapshot = snap;
      this.linkState = 'connected';
      this.lastError = null;
      void invoke('daemon_heartbeat').catch(() => {});
    } catch (err) {
      this.linkState = 'disconnected';
      this.lastError = err instanceof Error ? err.message : String(err);
    }
  }

  async notifyWindowBlur(): Promise<void> {
    if (!this.isTauri) return;
    try {
      await invoke('daemon_window_blur');
      await this.refresh();
    } catch {
      // Non-fatal if daemon is temporarily restarting; UI local jog already stopped.
    }
  }
}

export const daemon = new DaemonClientStore();
