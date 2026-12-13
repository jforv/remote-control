import React, { useEffect, useState } from "react";
import type {
  ControlCommandName,
  ControllerStatusDto,
  DiscoveredHostDto,
  GestureKind,
  InteractionMode,
  ParsedPairingUriDto,
} from "@slidedeck/shared-types";
import {
  ConnectionBadge,
  evaluateTimerStatus,
  FloatingMultiToolFab,
  GestureCanvas,
  StageButton,
} from "@slidedeck/ui-kit";
import { FabToolControllerService } from "./services/FabToolControllerService.js";
import { GestureControllerService } from "./services/GestureControllerService.js";
import { TauriRemoteClientService } from "./services/RemoteClientService.js";
import { VolumeNavigationService } from "./services/VolumeNavigationService.js";

const client = new TauriRemoteClientService();
const gestures = new GestureControllerService(client);
const fabTools = new FabToolControllerService(client);
const volumeNav = new VolumeNavigationService(client);

const MODES: InteractionMode[] = ["Hybrid", "FabOnly", "GestureOnly"];
const COMMAND_OPTIONS: ControlCommandName[] = [
  "NextSlide",
  "PrevSlide",
  "FirstSlide",
  "LastSlide",
  "StartPresentation",
  "EndPresentation",
  "ToggleBlank",
  "UndoAnnotation",
  "ClearAnnotations",
];

export const App: React.FC = () => {
  const [status, setStatus] = useState<ControllerStatusDto>({
    interactionMode: "Hybrid",
    volumeNavEnabled: true,
    activeTool: "Laser",
    overlayMode: "Hidden",
    lastActionLabel: "Ready for Stage Mode",
    gestureBindings: [
      { gesture: "SwipeLeft", command: "NextSlide" },
      { gesture: "SwipeRight", command: "PrevSlide" },
      { gesture: "TwoFingerTap", command: "ToggleBlank" },
    ],
    connectedHost: null,
    slideState: {
      appName: "Waiting for Host",
      currentSlide: 1,
      totalSlides: 1,
      isPresenting: false,
      blankMode: null,
      overlayMode: "Hidden",
    },
    speakerNotes:
      "Swipe left/right for slides, long-press + drag for instant laser, or use the Floating Multi-Tool FAB & hardware volume buttons.",
    currentPreviewDataUrl: null,
    timer: {
      running: false,
      elapsedSecs: 0,
      targetSecs: 900,
    },
    airMouseEnabled: false,
    floatingBubbleActive: false,
  });
  const [stageTab, setStageTab] = useState<"notes" | "preview" | "split">("split");
  const [elapsedTick, setElapsedTick] = useState(0);
  const [laserCoords, setLaserCoords] = useState<{ x: number; y: number } | null>(null);
  const [pairDrawerOpen, setPairDrawerOpen] = useState(false);
  const [gesturesDrawerOpen, setGesturesDrawerOpen] = useState(false);
  const [qrInput, setQrInput] = useState("");
  const [parsedPair, setParsedPair] = useState<ParsedPairingUriDto | null>(null);
  const [pairError, setPairError] = useState<string | null>(null);
  const [hosts, setHosts] = useState<DiscoveredHostDto[]>([]);

  useEffect(() => {
    client.getStatus().then(setStatus).catch(() => {});
    let unlisten: (() => void) | undefined;
    import("@tauri-apps/api/event")
      .then(({ listen }) =>
        listen<ControllerStatusDto>("controller-status", (e) => {
          setStatus(e.payload);
        }),
      )
      .then((fn) => {
        unlisten = fn;
      })
      .catch(() => {});
    return () => {
      if (unlisten) unlisten();
    };
  }, []);

  useEffect(() => {
    setElapsedTick(status.timer.elapsedSecs);
    if (!status.timer.running) return;
    const id = setInterval(() => {
      setElapsedTick((prev) => prev + 1);
    }, 1000);
    return () => clearInterval(id);
  }, [status.timer.running, status.timer.elapsedSecs]);

  useEffect(() => {
    if (!status.airMouseEnabled) return;
    let lastAt = performance.now();
    const degToRad = Math.PI / 180;
    const handleMotion = (ev: DeviceMotionEvent) => {
      const now = performance.now();
      const dtMs = now - lastAt;
      if (dtMs < 8) return;
      lastAt = now;
      const rot = ev.rotationRate;
      const acc = ev.accelerationIncludingGravity;
      const gx = (rot?.alpha ?? 0) * degToRad;
      const gy = (rot?.beta ?? 0) * degToRad;
      const gz = (rot?.gamma ?? 0) * degToRad;
      const ax = acc?.x ?? 0;
      const ay = acc?.y ?? 0;
      const az = acc?.z ?? 9.81;
      client
        .processImuSample(gx, gy, gz, ax, ay, az, dtMs / 1000)
        .then((coords) => {
          if (coords) {
            setLaserCoords({ x: coords[0], y: coords[1] });
          }
        })
        .catch(() => {});
    };
    window.addEventListener("devicemotion", handleMotion);
    return () => window.removeEventListener("devicemotion", handleMotion);
  }, [status.airMouseEnabled]);

  const toggleAirMouse = async () => {
    const next = !status.airMouseEnabled;
    if (next && typeof DeviceMotionEvent !== "undefined") {
      const maybeReq = (
        DeviceMotionEvent as unknown as { requestPermission?: () => Promise<string> }
      ).requestPermission;
      if (typeof maybeReq === "function") {
        try {
          const perm = await maybeReq();
          if (perm !== "granted") return;
        } catch {
          return;
        }
      }
    }
    const updated = await client.setAirMouseEnabled(next);
    setStatus(updated);
    if (!next) setLaserCoords(null);
  };

  const refreshHosts = () => {
    client.getDiscoveredHosts().then(setHosts).catch(() => {});
  };

  const handleParseQr = async () => {
    try {
      setPairError(null);
      const parsed = await client.parseQrPairingUri(qrInput.trim());
      setParsedPair(parsed);
    } catch (err) {
      setParsedPair(null);
      setPairError(String(err));
    }
  };

  const showFab = status.interactionMode !== "GestureOnly";
  const enableGestures = status.interactionMode !== "FabOnly";
  const timerEval = evaluateTimerStatus(elapsedTick, status.timer.targetSecs);
  const timerColor =
    timerEval.severity === "overtime"
      ? "#f87171"
      : timerEval.severity === "warning"
        ? "#facc15"
        : "var(--accent-connected)";

  return (
    <div style={{ height: "100vh", display: "flex", flexDirection: "column", background: "var(--bg-stage)" }}>
      <header
        style={{
          padding: "12px 16px",
          borderBottom: "1px solid var(--border-subtle)",
          display: "flex",
          justifyContent: "space-between",
          alignItems: "center",
          gap: "8px",
        }}
      >
        <ConnectionBadge
          state={status.connectedHost ? "Connected" : "Idle"}
          label={status.connectedHost ? `Stage · ${status.connectedHost}` : "Stage Mode"}
        />
        <div style={{ display: "flex", gap: "6px" }}>
          {MODES.map((mode) => (
            <StageButton
              key={mode}
              variant={status.interactionMode === mode ? "primary" : "secondary"}
              onClick={() => gestures.setMode(mode).then(setStatus)}
              style={{ minHeight: "36px", padding: "0 10px", fontSize: "12px" }}
            >
              {mode}
            </StageButton>
          ))}
        </div>
        <StageButton
          variant={status.volumeNavEnabled ? "primary" : "secondary"}
          onClick={() => volumeNav.toggle(!status.volumeNavEnabled).then(setStatus)}
          style={{ minHeight: "36px", padding: "0 10px", fontSize: "12px" }}
        >
          VOL {status.volumeNavEnabled ? "ON" : "OFF"}
        </StageButton>
        <StageButton
          variant={status.airMouseEnabled ? "primary" : "secondary"}
          onClick={() => toggleAirMouse().catch(() => {})}
          style={{ minHeight: "36px", padding: "0 10px", fontSize: "12px" }}
        >
          AIR {status.airMouseEnabled ? "ON" : "OFF"}
        </StageButton>
        {status.airMouseEnabled && (
          <StageButton
            variant="secondary"
            onClick={() => client.recenterAirMouse().then(setStatus)}
            style={{ minHeight: "36px", padding: "0 10px", fontSize: "12px" }}
          >
            CENTER
          </StageButton>
        )}
        <StageButton
          variant={pairDrawerOpen ? "primary" : "secondary"}
          onClick={() => {
            setPairDrawerOpen((v) => !v);
            setGesturesDrawerOpen(false);
            refreshHosts();
          }}
          style={{ minHeight: "36px", padding: "0 10px", fontSize: "12px" }}
        >
          PAIR
        </StageButton>
        <StageButton
          variant={gesturesDrawerOpen ? "primary" : "secondary"}
          onClick={() => {
            setGesturesDrawerOpen((v) => !v);
            setPairDrawerOpen(false);
          }}
          style={{ minHeight: "36px", padding: "0 10px", fontSize: "12px" }}
        >
          MAP
        </StageButton>
      </header>

      {gesturesDrawerOpen && (
        <section
          aria-label="Custom Gesture Remapping"
          style={{
            padding: "12px 16px",
            background: "var(--bg-surface)",
            borderBottom: "1px solid var(--border-subtle)",
            display: "grid",
            gap: "8px",
            maxHeight: "220px",
            overflowY: "auto",
          }}
        >
          {status.gestureBindings.map((b) => (
            <div
              key={b.gesture}
              style={{ display: "flex", justifyContent: "space-between", alignItems: "center", gap: "8px" }}
            >
              <span style={{ fontSize: "12px", fontFamily: "var(--font-mono)" }}>{b.gesture}</span>
              <select
                aria-label={`Command for ${b.gesture}`}
                value={b.command}
                onChange={(e) =>
                  gestures
                    .setBinding(b.gesture as GestureKind, e.target.value as ControlCommandName)
                    .then(setStatus)
                }
                style={{
                  padding: "4px 8px",
                  borderRadius: "6px",
                  border: "1px solid var(--border-subtle)",
                  background: "var(--bg-stage)",
                  color: "var(--text-primary)",
                  fontSize: "12px",
                }}
              >
                {COMMAND_OPTIONS.map((cmd) => (
                  <option key={cmd} value={cmd}>
                    {cmd}
                  </option>
                ))}
              </select>
            </div>
          ))}
        </section>
      )}

      {pairDrawerOpen && (
        <section
          aria-label="LAN Pairing"
          style={{
            padding: "12px 16px",
            background: "var(--bg-surface)",
            borderBottom: "1px solid var(--border-subtle)",
            display: "grid",
            gap: "8px",
          }}
        >
          <div style={{ display: "flex", gap: "8px" }}>
            <input
              type="text"
              value={qrInput}
              onChange={(e) => setQrInput(e.target.value)}
              placeholder="Paste scanned slidedeck://pair?... URI"
              style={{
                flex: 1,
                padding: "8px 10px",
                borderRadius: "8px",
                border: "1px solid var(--border-subtle)",
                background: "var(--bg-stage)",
                color: "var(--text-primary)",
                fontSize: "13px",
              }}
            />
            <StageButton variant="primary" onClick={handleParseQr} style={{ minHeight: "36px" }}>
              Parse QR
            </StageButton>
          </div>
          {pairError && <div style={{ color: "#fca5a5", fontSize: "12px" }}>{pairError}</div>}
          {parsedPair && (
            <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", gap: "8px", flexWrap: "wrap" }}>
              <div style={{ fontSize: "12px", color: "var(--accent-connected)", fontFamily: "var(--font-mono)" }}>
                Ready: {parsedPair.addr}:{parsedPair.port} · PIN {parsedPair.pinCode} · FP {parsedPair.pubkeyFingerprint}
              </div>
              <StageButton
                variant="primary"
                onClick={() =>
                  client
                    .connectHost(parsedPair.addr, parsedPair.port, parsedPair.pinCode)
                    .then((next) => {
                      setStatus(next);
                      setPairDrawerOpen(false);
                    })
                    .catch((err) => setPairError(String(err)))
                }
                style={{ minHeight: "34px", padding: "0 12px", fontSize: "12px" }}
              >
                Connect
              </StageButton>
            </div>
          )}
          {hosts.length > 0 && (
            <div style={{ fontSize: "12px", color: "var(--text-muted)" }}>
              Discovered Hosts: {hosts.map((h) => `${h.hostName} (${h.addr}:${h.port})`).join(", ")}
            </div>
          )}
        </section>
      )}

      <main style={{ flex: 1, position: "relative", overflow: "hidden" }}>
        <GestureCanvas
          enabled={enableGestures}
          activeTool={status.activeTool}
          pointerEnabled={
            enableGestures ||
            status.activeTool === "Laser" ||
            status.activeTool === "Spotlight" ||
            status.activeTool === "Ink"
          }
          onSwipeLeft={() => gestures.onSwipeNext().then(setStatus)}
          onSwipeRight={() => gestures.onSwipePrev().then(setStatus)}
          onTwoFingerTap={() => gestures.onTwoFingerBlank().then(setStatus)}
          onLaserMove={(x, y) => setLaserCoords({ x, y })}
          onLaserEnd={() => setLaserCoords(null)}
          onPointerSample={(x, y, mode, pressure) => {
            if (mode === "Hover" || mode === "InkUp") {
              setLaserCoords(null);
            } else {
              setLaserCoords({ x, y });
            }
            client.sendPointerSample(x, y, mode, pressure).catch(() => {});
          }}
        >
          <div
            style={{
              height: "100%",
              padding: "16px",
              display: "flex",
              flexDirection: "column",
              gap: "12px",
              justifyContent: "space-between",
            }}
          >
            <section
              style={{
                padding: "10px 14px",
                borderRadius: "12px",
                background: "var(--bg-surface)",
                border: "1px solid var(--border-subtle)",
                display: "flex",
                justifyContent: "space-between",
                alignItems: "center",
                gap: "8px",
                flexWrap: "wrap",
              }}
            >
              <div>
                <div style={{ fontSize: "11px", color: "var(--text-muted)" }}>
                  {status.slideState.appName} · Slide {status.slideState.currentSlide} / {status.slideState.totalSlides}
                </div>
                <div style={{ fontFamily: "var(--font-mono)", fontSize: "16px", fontWeight: 700, color: timerColor }}>
                  {timerEval.elapsedLabel} <span style={{ fontSize: "12px", opacity: 0.8 }}>({timerEval.remainingLabel})</span>
                </div>
              </div>
              <div style={{ display: "flex", gap: "6px" }}>
                <StageButton
                  variant={status.timer.running ? "secondary" : "primary"}
                  onClick={() =>
                    (status.timer.running ? client.pauseTimer() : client.startTimer()).then(setStatus)
                  }
                  style={{ minHeight: "32px", padding: "0 10px", fontSize: "12px" }}
                >
                  {status.timer.running ? "Pause" : "Start"}
                </StageButton>
                <StageButton
                  variant="secondary"
                  onClick={() => client.resetTimer().then(setStatus)}
                  style={{ minHeight: "32px", padding: "0 10px", fontSize: "12px" }}
                >
                  Reset
                </StageButton>
              </div>
            </section>

            <section
              style={{
                flex: 1,
                minHeight: 0,
                padding: "14px",
                borderRadius: "12px",
                background: "var(--bg-surface)",
                border: "1px solid var(--border-subtle)",
                display: "flex",
                flexDirection: "column",
                gap: "10px",
              }}
            >
              <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center" }}>
                <span style={{ fontSize: "12px", color: "var(--text-muted)" }}>Stage Mode</span>
                <div style={{ display: "flex", gap: "4px" }}>
                  {(["split", "notes", "preview"] as const).map((tab) => (
                    <StageButton
                      key={tab}
                      variant={stageTab === tab ? "primary" : "secondary"}
                      onClick={() => setStageTab(tab)}
                      style={{ minHeight: "28px", padding: "0 8px", fontSize: "11px", textTransform: "uppercase" }}
                    >
                      {tab}
                    </StageButton>
                  ))}
                </div>
              </div>

              {(stageTab === "preview" || stageTab === "split") && (
                <div
                  style={{
                    borderRadius: "8px",
                    border: "1px solid var(--border-subtle)",
                    background: "var(--bg-stage)",
                    minHeight: "110px",
                    maxHeight: stageTab === "split" ? "150px" : "260px",
                    display: "flex",
                    alignItems: "center",
                    justifyContent: "center",
                    overflow: "hidden",
                  }}
                >
                  {status.currentPreviewDataUrl ? (
                    <img
                      src={status.currentPreviewDataUrl}
                      alt={`Slide ${status.slideState.currentSlide} preview`}
                      style={{ maxWidth: "100%", maxHeight: "100%", objectFit: "contain" }}
                    />
                  ) : (
                    <span style={{ fontSize: "12px", color: "var(--text-muted)" }}>
                      Slide {status.slideState.currentSlide} preview cached on first sync
                    </span>
                  )}
                </div>
              )}

              {(stageTab === "notes" || stageTab === "split") && (
                <div style={{ overflowY: "auto", flex: 1 }}>
                  <div style={{ fontSize: "11px", color: "var(--text-muted)", marginBottom: "4px" }}>
                    Speaker Notes
                  </div>
                  <p style={{ margin: 0, lineHeight: 1.5, fontSize: "14px" }}>{status.speakerNotes}</p>
                </div>
              )}
            </section>

            <div
              aria-live="polite"
              style={{
                alignSelf: "center",
                padding: "8px 16px",
                borderRadius: "9999px",
                background: "var(--bg-surface)",
                border: "1px solid var(--border-subtle)",
                fontSize: "13px",
                color: "var(--text-muted)",
              }}
            >
              {laserCoords
                ? `Laser (${laserCoords.x.toFixed(2)}, ${laserCoords.y.toFixed(2)})`
                : status.lastActionLabel}
            </div>
          </div>
        </GestureCanvas>

        <FloatingMultiToolFab
          visible={showFab}
          activeTool={status.activeTool}
          onSelectTool={(tool) => fabTools.selectTool(tool).then(setStatus)}
        />
      </main>
    </div>
  );
};
