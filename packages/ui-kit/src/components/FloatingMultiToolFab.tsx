import React, { useRef, useState } from "react";
import type { RadialTool } from "@slidedeck/shared-types";
import {
  classifyRadialSector,
  RADIAL_TOOLS,
  snapFabToEdge,
} from "../utils/radialGeometry.js";

export interface FloatingMultiToolFabProps {
  visible: boolean;
  activeTool: RadialTool | null;
  onSelectTool: (tool: RadialTool) => void;
}

export const FloatingMultiToolFab: React.FC<FloatingMultiToolFabProps> = ({
  visible,
  activeTool,
  onSelectTool,
}) => {
  const [expanded, setExpanded] = useState(false);
  const [hoveredTool, setHoveredTool] = useState<RadialTool | null>(null);
  const [pos, setPos] = useState({ x: 20, y: 420 });
  const dragOrigin = useRef<{ startX: number; startY: number; fabX: number; fabY: number; moved: boolean } | null>(null);

  if (!visible) {
    return null;
  }

  const handlePointerDown = (e: React.PointerEvent<HTMLButtonElement>) => {
    e.currentTarget.setPointerCapture(e.pointerId);
    dragOrigin.current = {
      startX: e.clientX,
      startY: e.clientY,
      fabX: pos.x,
      fabY: pos.y,
      moved: false,
    };
  };

  const handlePointerMove = (e: React.PointerEvent<HTMLButtonElement>) => {
    const origin = dragOrigin.current;
    if (!origin) return;
    const dx = e.clientX - origin.startX;
    const dy = e.clientY - origin.startY;
    if (Math.hypot(dx, dy) > 8) {
      origin.moved = true;
    }
    if (expanded) {
      setHoveredTool(classifyRadialSector(dx, dy));
    } else if (origin.moved) {
      const vw = typeof window !== "undefined" ? window.innerWidth : 390;
      const vh = typeof window !== "undefined" ? window.innerHeight : 844;
      setPos({
        x: Math.max(12, Math.min(vw - 68, origin.fabX + dx)),
        y: Math.max(72, Math.min(vh - 84, origin.fabY + dy)),
      });
    }
  };

  const handlePointerUp = () => {
    const origin = dragOrigin.current;
    dragOrigin.current = null;
    if (!origin) return;

    if (expanded && hoveredTool) {
      onSelectTool(hoveredTool);
      setHoveredTool(null);
      setExpanded(false);
      return;
    }

    if (!origin.moved) {
      setExpanded((prev) => !prev);
      return;
    }

    const vw = typeof window !== "undefined" ? window.innerWidth : 390;
    setPos((prev) => ({ ...prev, x: snapFabToEdge(prev.x, vw) }));
  };

  return (
    <div
      style={{
        position: "fixed",
        left: `${pos.x}px`,
        top: `${pos.y}px`,
        zIndex: 50,
        touchAction: "none",
      }}
    >
      {expanded &&
        RADIAL_TOOLS.map((tool, index) => {
          const angle = ((index + 0.5) / RADIAL_TOOLS.length) * Math.PI * 2;
          const radius = 84;
          const tx = Math.cos(angle) * radius;
          const ty = Math.sin(angle) * radius;
          const isActive = activeTool === tool.id || hoveredTool === tool.id;
          return (
            <button
              key={tool.id}
              type="button"
              aria-label={tool.label}
              onClick={() => {
                onSelectTool(tool.id);
                setExpanded(false);
              }}
              style={{
                position: "absolute",
                left: `${tx + 4}px`,
                top: `${ty + 4}px`,
                width: "48px",
                height: "48px",
                borderRadius: "50%",
                border: isActive ? "2px solid var(--accent-primary)" : "1px solid var(--border-subtle)",
                backgroundColor: isActive ? "var(--accent-primary)" : "var(--bg-surface)",
                color: "var(--text-primary)",
                fontSize: "11px",
                fontWeight: 700,
                cursor: "pointer",
              }}
            >
              {tool.short}
            </button>
          );
        })}

      <button
        type="button"
        aria-label="Floating Multi-Tool FAB"
        aria-expanded={expanded}
        onPointerDown={handlePointerDown}
        onPointerMove={handlePointerMove}
        onPointerUp={handlePointerUp}
        style={{
          width: "56px",
          height: "56px",
          borderRadius: "50%",
          border: "2px solid var(--accent-primary)",
          backgroundColor: expanded ? "var(--accent-primary)" : "var(--bg-surface)",
          color: "var(--text-primary)",
          fontWeight: 700,
          fontSize: "12px",
          cursor: "grab",
          boxShadow: "0 8px 24px rgba(0, 0, 0, 0.55)",
        }}
      >
        {expanded ? "CLOSE" : activeTool ? activeTool.slice(0, 3).toUpperCase() : "TOOLS"}
      </button>
    </div>
  );
};
