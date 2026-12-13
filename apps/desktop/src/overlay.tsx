import React, { useEffect, useRef } from "react";
import ReactDOM from "react-dom/client";
import type { OverlayFrameSnapshotDto } from "@slidedeck/shared-types";
import { renderOverlayFrame } from "@slidedeck/ui-kit";

const OverlayCanvas: React.FC = () => {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const latestSnapshotRef = useRef<OverlayFrameSnapshotDto | null>(null);
  const dirtyRef = useRef(false);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    let rafId = 0;

    const syncCanvasSize = () => {
      const canvas = canvasRef.current;
      if (!canvas) return;
      const dpr = window.devicePixelRatio || 1;
      const width = window.innerWidth;
      const height = window.innerHeight;
      canvas.width = Math.max(1, Math.floor(width * dpr));
      canvas.height = Math.max(1, Math.floor(height * dpr));
      const ctx = canvas.getContext("2d");
      if (ctx) {
        ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      }
      dirtyRef.current = true;
    };

    const tick = () => {
      if (dirtyRef.current && latestSnapshotRef.current && canvasRef.current) {
        const ctx = canvasRef.current.getContext("2d");
        if (ctx) {
          renderOverlayFrame(ctx, window.innerWidth, window.innerHeight, latestSnapshotRef.current);
        }
        dirtyRef.current = false;
      }
      rafId = window.requestAnimationFrame(tick);
    };

    syncCanvasSize();
    window.addEventListener("resize", syncCanvasSize);
    rafId = window.requestAnimationFrame(tick);

    import("@tauri-apps/api/event")
      .then(({ listen }) =>
        listen<OverlayFrameSnapshotDto>("overlay-frame", (e) => {
          latestSnapshotRef.current = e.payload;
          dirtyRef.current = true;
        }),
      )
      .then((fn) => {
        unlisten = fn;
      })
      .catch(() => {});

    return () => {
      window.removeEventListener("resize", syncCanvasSize);
      window.cancelAnimationFrame(rafId);
      if (unlisten) unlisten();
    };
  }, []);

  return <canvas ref={canvasRef} style={{ width: "100vw", height: "100vh", display: "block" }} />;
};

ReactDOM.createRoot(document.getElementById("overlay-root") as HTMLElement).render(
  <React.StrictMode>
    <OverlayCanvas />
  </React.StrictMode>,
);
