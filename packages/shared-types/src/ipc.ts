import type { InteractionMode, OverlayMode, RadialTool, SlideStateDto } from "./protocol.js";

export interface PairingBundleDto {
  hostName: string;
  hostAddr: string;
  port: number;
  pinCode: string;
  pubkeyFingerprint: string;
  expiresAtUnix: number;
  qrUri: string;
  qrSvg: string;
}

export interface TrustedDeviceDto {
  deviceId: string;
  deviceName: string;
  pubkeyFingerprint: string;
  pairedAtUnix: number;
  revoked: boolean;
}

export interface DiscoveredHostDto {
  hostName: string;
  addr: string;
  port: number;
  pubkeyFingerprint: string;
}

export interface ParsedPairingUriDto {
  addr: string;
  port: number;
  pubkeyFingerprint: string;
  pinCode: string;
  expiresAtUnix: number;
}

export interface HostStatusDto {
  sessionState: string;
  connectedDevice: string | null;
  activeAdapter: string;
  slideState: SlideStateDto;
  auditTrail: string[];
  trustedDevices: TrustedDeviceDto[];
}

export interface ControllerStatusDto {
  interactionMode: InteractionMode;
  volumeNavEnabled: boolean;
  activeTool: RadialTool | null;
  overlayMode: OverlayMode;
  lastActionLabel: string;
}
