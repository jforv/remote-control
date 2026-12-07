import React, { useRef } from "react";

export interface GestureCanvasProps {
  enabled: boolean;
  onSwipeLeft: () => void;
  onSwipeRight: () => void;
  onTwoFingerTap: () => void;
  onLaserMove: (xNorm: number, yNorm: number) => void;
  onLaserEnd: () => void;
  children?: React.ReactNode;
}

export const GestureCanvas: React.FC<GestureCanvasProps> = ({
  enabled,
  onSwipeLeft,
  onSwipeRight,
  onTwoFingerTap,
  onLaserMove,
  onLaserEnd,
  children,
}) => {
  const activePointers = useRef<Map<number, { x: number; y: number; downAt: number }>>(new Map());
  const laserActive = useRef(false);
  const longPressTimer = useRef<ReturnType<typeof setTimeout> | null>(null);

  const clearTimer = () => {
    if (longPressTimer.current !== null) {
      clearTimeout(longPressTimer.current);
      longPressTimer.current = null;
    }
  };

  const handlePointerDown = (e: React.PointerEvent<HTMLDivElement>) => {
    if (!enabled) return;
    activePointers.current.set(e.pointerId, {
      x: e.clientX,
      y: e.clientY,
      downAt: performance.now(),
    });

    if (activePointers.current.size === 1) {
      const rect = e.currentTarget.getBoundingClientRect();
      const xNorm = (e.clientX - rect.left) / Math.max(1, rect.width);
      const yNorm = (e.clientY - rect.top) / Math.max(1, rect.height);
      clearTimer();
      longPressTimer.current = setTimeout(() => {
        laserActive.current = true;
        onLaserMove(xNorm, yNorm);
      }, 250);
    } else {
      clearTimer();
    }
  };

  const handlePointerMove = (e: React.PointerEvent<HTMLDivElement>) => {
    if (!enabled || !laserActive.current) return;
    const rect = e.currentTarget.getBoundingClientRect();
    const xNorm = Math.max(0, Math.min(1, (e.clientX - rect.left) / Math.max(1, rect.width)));
    const yNorm = Math.max(0, Math.min(1, (e.clientY - rect.top) / Math.max(1, rect.height)));
    onLaserMove(xNorm, yNorm);
  };

  const handlePointerUp = (e: React.PointerEvent<HTMLDivElement>) => {
    if (!enabled) return;
    clearTimer();
    const entry = activePointers.current.get(e.pointerId);
    const totalCount = activePointers.current.size;
    activePointers.current.delete(e.pointerId);

    if (laserActive.current) {
      if (activePointers.current.size === 0) {
        laserActive.current = false;
        onLaserEnd();
      }
      return;
    }

    if (!entry) return;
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
        if (laserActive.current) {
          laserActive.current = false;
          onLaserEnd();
        }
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
