import type {
  ControlCommandName,
  HostStatusDto,
  PairingBundleDto,
} from "@slidedeck/shared-types";

export interface IHostBridge {
  getHostStatus(): Promise<HostStatusDto>;
  createPairingSession(): Promise<PairingBundleDto>;
  executeCommand(command: ControlCommandName): Promise<HostStatusDto>;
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

  async revokeActiveSession(): Promise<HostStatusDto> {
    return this.invoke<HostStatusDto>("revoke_active_session");
  }

  async revokeDevice(deviceId: string): Promise<HostStatusDto> {
    return this.invoke<HostStatusDto>("revoke_device", { deviceId });
  }
}
