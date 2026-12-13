import React, { useRef } from "react";
import type { PointerMode, RadialTool } from "@slidedeck/shared-types";

const MIN_SAMPLE_INTERVAL_MS = 8.0;

export interface GestureCanvasProps {
  enabled: boolean;
  activeTool?: RadialTool | null;
  pointerEnabled?: boolean;
  onSwipeLeft: () => void;
  onSwipeRight: () => void;
  onTwoFingerTap: () => void;
  onLaserMove: (xNorm: number, yNorm: number) => void;
  onLaserEnd: () => void;
  onPointerSample?: (xNorm: number, yNorm: number, mode: PointerMode, pressure: number) => void;
  children?: React.ReactNode;
}

export const GestureCanvas: React.FC<GestureCanvasProps> = ({
  enabled,
  activeTool,
  pointerEnabled = enabled,
  onSwipeLeft,
  onSwipeRight,
  onTwoFingerTap,
  onLaserMove,
  onLaserEnd,
  onPointerSample,
  children,
}) => {
  const activePointers = useRef<Map<number, { x: number; y: number; downAt: number }>>(new Map());
  const pointerStreamActive = useRef(false);
  const activeStreamMode = useRef<PointerMode>("Laser");
  const lastSampleAt = useRef(0);
  const lastCoords = useRef({ x: 0.5, y: 0.5 });
  const longPressTimer = useRef<ReturnType<typeof setTimeout> | null>(null);

  const clearTimer = () => {
    if (longPressTimer.current !== null) {
      clearTimeout(longPressTimer.current);
      longPressTimer.current = null;
    }
  };

  const resolveToolMode = (): PointerMode => {
    if (activeTool === "Spotlight") return "Spotlight";
    if (activeTool === "Ink") return "InkMove";
    return "Laser";
  };

  const normalizeCoords = (e: React.PointerEvent<HTMLDivElement>) => {
    const rect = e.currentTarget.getBoundingClientRect();
    const xNorm = Math.max(0, Math.min(1, (e.clientX - rect.left) / Math.max(1, rect.width)));
    const yNorm = Math.max(0, Math.min(1, (e.clientY - rect.top) / Math.max(1, rect.height)));
    const pressure = Math.max(1, Math.min(255, Math.round((e.pressure || 0.8) * 255)));
    return { xNorm, yNorm, pressure };
  };

  const emitSample = (xNorm: number, yNorm: number, mode: PointerMode, pressure: number, throttle: boolean) => {
    const now = performance.now();
    if (throttle && now - lastSampleAt.current < MIN_SAMPLE_INTERVAL_MS) {
      return;
    }
    lastSampleAt.current = now;
    lastCoords.current = { x: xNorm, y: yNorm };
    onPointerSample?.(xNorm, yNorm, mode, pressure);
    onLaserMove(xNorm, yNorm);
  };

  const endStream = () => {
    if (!pointerStreamActive.current) return;
    pointerStreamActive.current = false;
    const endMode: PointerMode = activeStreamMode.current === "InkMove" ? "InkUp" : "Hover";
    onPointerSample?.(lastCoords.current.x, lastCoords.current.y, endMode, 0);
    onLaserEnd();
  };

  const handlePointerDown = (e: React.PointerEvent<HTMLDivElement>) => {
    if (!enabled && !pointerEnabled) return;
    activePointers.current.set(e.pointerId, {
      x: e.clientX,
      y: e.clientY,
      downAt: performance.now(),
    });

    if (activePointers.current.size !== 1) {
      clearTimer();
      return;
    }

    const { xNorm, yNorm, pressure } = normalizeCoords(e);
    if (pointerEnabled && activeTool === "Ink") {
      clearTimer();
      pointerStreamActive.current = true;
      activeStreamMode.current = "InkMove";
      lastCoords.current = { x: xNorm, y: yNorm };
      onPointerSample?.(xNorm, yNorm, "InkDown", pressure);
      onLaserMove(xNorm, yNorm);
      return;
    }

    if (!enabled && pointerEnabled) {
      clearTimer();
      const mode = resolveToolMode();
      pointerStreamActive.current = true;
      activeStreamMode.current = mode;
      emitSample(xNorm, yNorm, mode, pressure, false);
      return;
    }

    clearTimer();
    longPressTimer.current = setTimeout(() => {
      const mode = resolveToolMode();
      pointerStreamActive.current = true;
      activeStreamMode.current = mode;
      emitSample(xNorm, yNorm, mode, pressure, false);
    }, 250);
  };

  const handlePointerMove = (e: React.PointerEvent<HTMLDivElement>) => {
    if ((!enabled && !pointerEnabled) || !pointerStreamActive.current) return;
    const { xNorm, yNorm, pressure } = normalizeCoords(e);
    emitSample(xNorm, yNorm, activeStreamMode.current, pressure, true);
  };

  const handlePointerUp = (e: React.PointerEvent<HTMLDivElement>) => {
    if (!enabled && !pointerEnabled) return;
    clearTimer();
    const entry = activePointers.current.get(e.pointerId);
    const totalCount = activePointers.current.size;
    activePointers.current.delete(e.pointerId);

    if (pointerStreamActive.current) {
      if (activePointers.current.size === 0) {
        endStream();
      }
      return;
    }

    if (!enabled || !entry) return;
    const dx = e.clientX - entry.x;
    const dy = e.clientY - entry.y;
    const dist = Math.hypot(dx, dy);

    if (totalCount === 2 && dist < 18) {
      onTwoFingerTap();
    } else if (totalCount === 1 && dist >= 48 && Math.abs(dx) >= Math.abs(dy)) {
      if (dx < 0) onSwipeLeft();
      else onSwipeRight();
    }
  };

  return (
    <div
      onPointerDown={handlePointerDown}
      onPointerMove={handlePointerMove}
      onPointerUp={handlePointerUp}
      onPointerCancel={() => {
        clearTimer();
        activePointers.current.clear();
        endStream();
      }}
      style={{
        position: "relative",
        width: "100%",
        height: "100%",
        touchAction: "none",
        userSelect: "none",
      }}
    >
      {children}
    </div>
  );
};
