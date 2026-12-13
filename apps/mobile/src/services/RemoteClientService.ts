import type {
  ControlCommandName,
  ControllerStatusDto,
  DiscoveredHostDto,
  FloatingBubbleStateDto,
  GestureKind,
  InteractionMode,
  ParsedPairingUriDto,
  PointerMode,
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
  sendPointerSample(xNorm: number, yNorm: number, mode: PointerMode, pressure?: number): Promise<void>;
  connectHost(addr: string, port: number, pinCode: string, deviceName?: string): Promise<ControllerStatusDto>;
  startTimer(): Promise<ControllerStatusDto>;
  pauseTimer(): Promise<ControllerStatusDto>;
  resetTimer(): Promise<ControllerStatusDto>;
  setTimerTarget(targetSecs: number): Promise<ControllerStatusDto>;
  setAirMouseEnabled(enabled: boolean): Promise<ControllerStatusDto>;
  recenterAirMouse(): Promise<ControllerStatusDto>;
  processImuSample(
    gx: number,
    gy: number,
    gz: number,
    ax: number,
    ay: number,
    az: number,
    dtSecs: number,
  ): Promise<[number, number] | null>;
  setFloatingBubbleEnabled(enabled: boolean): Promise<FloatingBubbleStateDto>;
  getFloatingBubbleState(): Promise<FloatingBubbleStateDto>;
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

  async sendPointerSample(
    xNorm: number,
    yNorm: number,
    mode: PointerMode,
    pressure?: number,
  ): Promise<void> {
    return this.invoke<void>("send_pointer_sample", {
      xNorm,
      yNorm,
      mode,
      pressure,
    });
  }

  async connectHost(
    addr: string,
    port: number,
    pinCode: string,
    deviceName?: string,
  ): Promise<ControllerStatusDto> {
    return this.invoke<ControllerStatusDto>("connect_host", {
      addr,
      port,
      pinCode,
      deviceName,
    });
  }

  async startTimer(): Promise<ControllerStatusDto> {
    return this.invoke<ControllerStatusDto>("start_timer");
  }

  async pauseTimer(): Promise<ControllerStatusDto> {
    return this.invoke<ControllerStatusDto>("pause_timer");
  }

  async resetTimer(): Promise<ControllerStatusDto> {
    return this.invoke<ControllerStatusDto>("reset_timer");
  }

  async setTimerTarget(targetSecs: number): Promise<ControllerStatusDto> {
    return this.invoke<ControllerStatusDto>("set_timer_target", { targetSecs });
  }

  async setAirMouseEnabled(enabled: boolean): Promise<ControllerStatusDto> {
    return this.invoke<ControllerStatusDto>("set_air_mouse_enabled", { enabled });
  }

  async recenterAirMouse(): Promise<ControllerStatusDto> {
    return this.invoke<ControllerStatusDto>("recenter_air_mouse");
  }

  async processImuSample(
    gx: number,
    gy: number,
    gz: number,
    ax: number,
    ay: number,
    az: number,
    dtSecs: number,
  ): Promise<[number, number] | null> {
    return this.invoke<[number, number] | null>("process_imu_sample", {
      gx,
      gy,
      gz,
      ax,
      ay,
      az,
      dtSecs,
    });
  }

  async setFloatingBubbleEnabled(enabled: boolean): Promise<FloatingBubbleStateDto> {
    return this.invoke<FloatingBubbleStateDto>("set_floating_bubble_enabled", { enabled });
  }

  async getFloatingBubbleState(): Promise<FloatingBubbleStateDto> {
    return this.invoke<FloatingBubbleStateDto>("get_floating_bubble_state");
  }
}
