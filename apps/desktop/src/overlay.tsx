import React, { useEffect, useRef } from "react";
import ReactDOM from "react-dom/client";
import type { OverlayFrameSnapshotDto } from "@slidedeck/shared-types";

const OverlayCanvas: React.FC = () => {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    const renderSnapshot = (snap: OverlayFrameSnapshotDto) => {
      const canvas = canvasRef.current;
      if (!canvas) return;
      const ctx = canvas.getContext("2d");
      if (!ctx) return;

      canvas.width = window.innerWidth;
      canvas.height = window.innerHeight;
      ctx.clearRect(0, 0, canvas.width, canvas.height);

      if (snap.mode === "Spotlight" && snap.pointer) {
        ctx.fillStyle = "rgba(0, 0, 0, 0.55)";
        ctx.fillRect(0, 0, canvas.width, canvas.height);
        ctx.globalCompositeOperation = "destination-out";
        ctx.beginPath();
        ctx.arc(
          snap.pointer.x * canvas.width,
          snap.pointer.y * canvas.height,
          snap.spotlightRadius * Math.min(canvas.width, canvas.height),
          0,
          Math.PI * 2,
        );
        ctx.fill();
        ctx.globalCompositeOperation = "source-over";
      }

      if (snap.mode === "Laser" && snap.pointer) {
        const px = snap.pointer.x * canvas.width;
        const py = snap.pointer.y * canvas.height;
        ctx.fillStyle = "rgba(239, 68, 68, 0.95)";
        ctx.beginPath();
        ctx.arc(px, py, 8, 0, Math.PI * 2);
        ctx.fill();
      }
    };

    import("@tauri-apps/api/event")
      .then(({ listen }) =>
        listen<OverlayFrameSnapshotDto>("overlay-frame", (e) => renderSnapshot(e.payload)),
      )
      .then((fn) => {
        unlisten = fn;
      })
      .catch(() => {});

    return () => {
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
