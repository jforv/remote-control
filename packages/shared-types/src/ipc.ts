import type { InteractionMode, OverlayMode, RadialTool, SlideStateDto } from "./protocol.js";

export interface PairingBundleDto {
  hostName: string;
  hostAddr: string;
  port: number;
  pinCode: string;
  pubkeyFingerprint: string;
  expiresAtUnix: number;
  qrUri: string;
}

export interface HostStatusDto {
  sessionState: string;
  connectedDevice: string | null;
  activeAdapter: string;
  slideState: SlideStateDto;
  auditTrail: string[];
}

export interface ControllerStatusDto {
  interactionMode: InteractionMode;
  volumeNavEnabled: boolean;
  activeTool: RadialTool | null;
  overlayMode: OverlayMode;
  lastActionLabel: string;
}
