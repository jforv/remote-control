import type { RadialTool } from "@slidedeck/shared-types";

export const RADIAL_TOOLS: readonly { id: RadialTool; label: string; short: string }[] = [
  { id: "Laser", label: "Laser Pointer", short: "LSR" },
  { id: "Spotlight", label: "Spotlight", short: "SPT" },
  { id: "Ink", label: "Ink Pen", short: "INK" },
  { id: "BlankScreen", label: "Blank Screen", short: "BLK" },
  { id: "AirMouse", label: "Air-Mouse", short: "AIR" },
  { id: "VolumeNav", label: "Volume Nav", short: "VOL" },
];

export function classifyRadialSector(
  dx: number,
  dy: number,
  deadZoneRadius = 24,
): RadialTool | null {
  const r = Math.hypot(dx, dy);
  if (r < deadZoneRadius) {
    return null;
  }
  const tau = Math.PI * 2;
  let angle = Math.atan2(dy, dx);
  if (angle < 0) {
    angle += tau;
  }
  const sectorWidth = tau / RADIAL_TOOLS.length;
  const idx = Math.floor(angle / sectorWidth) % RADIAL_TOOLS.length;
  return RADIAL_TOOLS[idx]?.id ?? null;
}

export function snapFabToEdge(
  x: number,
  viewportWidth: number,
  margin = 20,
  fabSize = 56,
): number {
  const midpoint = viewportWidth / 2;
  return x + fabSize / 2 < midpoint
    ? margin
    : Math.max(margin, viewportWidth - fabSize - margin);
}
