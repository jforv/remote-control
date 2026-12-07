import type { ControllerStatusDto, InteractionMode, RadialTool } from "@slidedeck/shared-types";

export interface IRemoteClientService {
  getStatus(): Promise<ControllerStatusDto>;
  setInteractionMode(mode: InteractionMode): Promise<ControllerStatusDto>;
  setVolumeNavEnabled(enabled: boolean): Promise<ControllerStatusDto>;
  selectRadialTool(tool: RadialTool): Promise<ControllerStatusDto>;
  dispatchGesture(trigger: string): Promise<ControllerStatusDto>;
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

  async selectRadialTool(tool: RadialTool): Promise<ControllerStatusDto> {
    return this.invoke<ControllerStatusDto>("select_radial_tool", { tool });
  }

  async dispatchGesture(trigger: string): Promise<ControllerStatusDto> {
    return this.invoke<ControllerStatusDto>("dispatch_gesture_trigger", { trigger });
  }
}
