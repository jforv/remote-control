import type {
  ControlCommandName,
  HostStatusDto,
  MonitorInfoDto,
  OverlayMode,
  PairingBundleDto,
} from "@slidedeck/shared-types";

export interface IHostBridge {
  getHostStatus(): Promise<HostStatusDto>;
  createPairingSession(): Promise<PairingBundleDto>;
  executeCommand(command: ControlCommandName): Promise<HostStatusDto>;
  listMonitors(): Promise<MonitorInfoDto[]>;
  setOverlayMonitor(monitorId: string): Promise<HostStatusDto>;
  setOverlayMode(mode: OverlayMode): Promise<HostStatusDto>;
  adjustSpotlightRadius(delta: number): Promise<void>;
  revokeActiveSession(): Promise<HostStatusDto>;
  revokeDevice(deviceId: string): Promise<HostStatusDto>;
}

export class TauriHostBridge implements IHostBridge {
  private async invoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
    const { invoke } = await import("@tauri-apps/api/core");
    return invoke<T>(cmd, args);
  }

  async getHostStatus(): Promise<HostStatusDto> {
    return this.invoke<HostStatusDto>("get_host_status");
  }

  async createPairingSession(): Promise<PairingBundleDto> {
    return this.invoke<PairingBundleDto>("create_pairing_session");
  }

  async executeCommand(command: ControlCommandName): Promise<HostStatusDto> {
    return this.invoke<HostStatusDto>("execute_command", { command });
  }

  async listMonitors(): Promise<MonitorInfoDto[]> {
    return this.invoke<MonitorInfoDto[]>("list_monitors");
  }

  async setOverlayMonitor(monitorId: string): Promise<HostStatusDto> {
    return this.invoke<HostStatusDto>("set_overlay_monitor", { monitorId });
  }

  async setOverlayMode(mode: OverlayMode): Promise<HostStatusDto> {
    return this.invoke<HostStatusDto>("set_overlay_mode", { mode });
  }

  async adjustSpotlightRadius(delta: number): Promise<void> {
    return this.invoke<void>("adjust_spotlight_radius", { delta });
  }

  async revokeActiveSession(): Promise<HostStatusDto> {
    return this.invoke<HostStatusDto>("revoke_active_session");
  }

  async revokeDevice(deviceId: string): Promise<HostStatusDto> {
    return this.invoke<HostStatusDto>("revoke_device", { deviceId });
  }
}
