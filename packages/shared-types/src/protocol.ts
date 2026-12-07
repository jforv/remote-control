export type BlankMode = "Black" | "White";

export type OverlayMode = "Hidden" | "Laser" | "Spotlight" | "Ink";

export type InteractionMode = "Hybrid" | "FabOnly" | "GestureOnly";

export type RadialTool =
  | "Laser"
  | "Spotlight"
  | "Ink"
  | "BlankScreen"
  | "AirMouse"
  | "VolumeNav";

export type PointerMode =
  | "Hover"
  | "Laser"
  | "Spotlight"
  | "InkDown"
  | "InkMove"
  | "InkUp";

export type ControlCommandName =
  | "NextSlide"
  | "PrevSlide"
  | "FirstSlide"
  | "LastSlide"
  | "StartPresentation"
  | "EndPresentation"
  | "ToggleBlank"
  | "UndoAnnotation"
  | "ClearAnnotations";

export interface SlideStateDto {
  appName: string;
  currentSlide: number;
  totalSlides: number;
  isPresenting: boolean;
  blankMode: BlankMode | null;
  overlayMode: OverlayMode;
}

export interface Point2D {
  x: number;
  y: number;
}

export interface OverlayFrameSnapshotDto {
  mode: OverlayMode;
  pointer: Point2D | null;
  spotlightRadius: number;
  trail: Array<{ x: number; y: number; timestampUs: number }>;
  committedStrokes: Point2D[][];
  activeStroke: Point2D[];
}
