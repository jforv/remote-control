import type {
  ControlCommandName,
  ControllerStatusDto,
  DiscoveredHostDto,
  GestureKind,
  InteractionMode,
  ParsedPairingUriDto,
  RadialTool,
} from "@slidedeck/shared-types";

export interface IRemoteClientService {
  getStatus(): Promise<ControllerStatusDto>;
  setInteractionMode(mode: InteractionMode): Promise<ControllerStatusDto>;
  setVolumeNavEnabled(enabled: boolean): Promise<ControllerStatusDto>;
  setGestureBinding(gesture: GestureKind, command: ControlCommandName): Promise<ControllerStatusDto>;
  selectRadialTool(tool: RadialTool): Promise<ControllerStatusDto>;
  dispatchGesture(trigger: string): Promise<ControllerStatusDto>;
  parseQrPairingUri(uri: string): Promise<ParsedPairingUriDto>;
  getDiscoveredHosts(): Promise<DiscoveredHostDto[]>;
}

export class TauriRemoteClientService implements IRemoteClientService {
  private async invoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
    const { invoke } = await import("@tauri-apps/api/core");
    return invoke<T>(cmd, args);
  }

  async getStatus(): Promise<ControllerStatusDto> {
    return this.invoke<ControllerStatusDto>("get_controller_status");
  }

  async setInteractionMode(mode: InteractionMode): Promise<ControllerStatusDto> {
    return this.invoke<ControllerStatusDto>("set_interaction_mode", { mode });
  }

  async setVolumeNavEnabled(enabled: boolean): Promise<ControllerStatusDto> {
    return this.invoke<ControllerStatusDto>("set_volume_nav_enabled", { enabled });
  }

  async setGestureBinding(
    gesture: GestureKind,
    command: ControlCommandName,
  ): Promise<ControllerStatusDto> {
    return this.invoke<ControllerStatusDto>("set_gesture_binding", { gesture, command });
  }

  async selectRadialTool(tool: RadialTool): Promise<ControllerStatusDto> {
    return this.invoke<ControllerStatusDto>("select_radial_tool", { tool });
  }

  async dispatchGesture(trigger: string): Promise<ControllerStatusDto> {
    return this.invoke<ControllerStatusDto>("dispatch_gesture_trigger", { trigger });
  }

  async parseQrPairingUri(uri: string): Promise<ParsedPairingUriDto> {
    return this.invoke<ParsedPairingUriDto>("parse_qr_pairing_uri", { uri });
  }

  async getDiscoveredHosts(): Promise<DiscoveredHostDto[]> {
    return this.invoke<DiscoveredHostDto[]>("get_discovered_hosts");
  }
}
