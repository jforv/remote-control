import type {
  ControlCommandName,
  InteractionMode,
  OverlayMode,
  RadialTool,
  SlideStateDto,
} from "./protocol.js";

export type GestureKind =
  | "SwipeLeft"
  | "SwipeRight"
  | "TwoFingerTap"
  | "TwoFingerSwipeLeft"
  | "TwoFingerSwipeDown"
  | "ThreeFingerSwipeUp"
  | "ThreeFingerSwipeDown";

export interface GestureBindingDto {
  gesture: GestureKind;
  command: ControlCommandName;
}

export type HapticPattern = "NextSlideTick" | "PrevSlideDoubleTick" | "BlankHeavyPulse";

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

export interface MonitorInfoDto {
  id: string;
  name: string;
  x: number;
  y: number;
  width: number;
  height: number;
  scaleFactor: number;
  isPrimary: boolean;
}

export interface HostStatusDto {
  sessionState: string;
  connectedDevice: string | null;
  activeAdapter: string;
  slideState: SlideStateDto;
  auditTrail: string[];
  trustedDevices: TrustedDeviceDto[];
  selectedMonitorId: string | null;
  overlayClickThrough: boolean;
  lanPort: number | null;
}

export interface PresentationTimerDto {
  running: boolean;
  elapsedSecs: number;
  targetSecs: number;
}

export interface FloatingBubbleStateDto {
  supported: boolean;
  permissionGranted: boolean;
  active: boolean;
}

export interface ControllerStatusDto {
  interactionMode: InteractionMode;
  volumeNavEnabled: boolean;
  activeTool: RadialTool | null;
  overlayMode: OverlayMode;
  lastActionLabel: string;
  gestureBindings: GestureBindingDto[];
  connectedHost: string | null;
  slideState: SlideStateDto;
  speakerNotes: string;
  currentPreviewDataUrl: string | null;
  timer: PresentationTimerDto;
  airMouseEnabled: boolean;
  floatingBubbleActive: boolean;
}
