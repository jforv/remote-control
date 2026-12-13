import React, { useEffect, useState } from "react";
import type { HostStatusDto, MonitorInfoDto, OverlayMode, PairingBundleDto } from "@slidedeck/shared-types";
import { ConnectionBadge, StageButton } from "@slidedeck/ui-kit";
import { TauriHostBridge } from "./services/HostBridgeService.js";

const bridge = new TauriHostBridge();
const OVERLAY_MODES: OverlayMode[] = ["Hidden", "Laser", "Spotlight", "Ink"];

export const App: React.FC = () => {
  const [status, setStatus] = useState<HostStatusDto | null>(null);
  const [monitors, setMonitors] = useState<MonitorInfoDto[]>([]);
  const [pairing, setPairing] = useState<PairingBundleDto | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    bridge
      .getHostStatus()
      .then(setStatus)
      .catch((err) => setError(String(err)));
    bridge
      .listMonitors()
      .then(setMonitors)
      .catch(() => {});
  }, []);

  const handlePair = async () => {
    try {
      setError(null);
      const bundle = await bridge.createPairingSession();
      setPairing(bundle);
      setStatus(await bridge.getHostStatus());
    } catch (err) {
      setError(String(err));
    }
  };

  return (
    <main style={{ padding: "24px", maxWidth: "720px", margin: "0 auto", display: "grid", gap: "16px" }}>
      <header style={{ display: "flex", justifyContent: "space-between", alignItems: "center" }}>
        <div>
          <h1 style={{ margin: 0, fontSize: "20px" }}>SlideDeck Remote Host</h1>
          <p style={{ margin: "4px 0 0", color: "var(--text-muted)", fontSize: "13px" }}>
            {status?.activeAdapter ?? "Initializing adapter..."}
          </p>
        </div>
        <ConnectionBadge state={status?.sessionState ?? "Idle"} />
      </header>

      {error && (
        <div role="alert" style={{ padding: "12px", borderRadius: "8px", background: "#2a1215", color: "#fca5a5" }}>
          {error}
        </div>
      )}

      <section style={{ padding: "16px", borderRadius: "12px", background: "var(--bg-surface)", border: "1px solid var(--border-subtle)" }}>
        <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center" }}>
          <div>
            <div style={{ fontSize: "12px", color: "var(--text-muted)" }}>Active Slide</div>
            <div style={{ fontSize: "24px", fontWeight: 700 }}>
              {status ? `${status.slideState.currentSlide} / ${status.slideState.totalSlides}` : "—"}
            </div>
          </div>
          <div style={{ display: "flex", gap: "8px" }}>
            <StageButton onClick={() => bridge.executeCommand("PrevSlide").then(setStatus)}>
              Prev
            </StageButton>
            <StageButton variant="primary" onClick={() => bridge.executeCommand("NextSlide").then(setStatus)}>
              Next
            </StageButton>
            <StageButton variant="danger" onClick={() => bridge.revokeActiveSession().then(setStatus)}>
              Kill-Switch
            </StageButton>
          </div>
        </div>
      </section>

      <section style={{ padding: "16px", borderRadius: "12px", background: "var(--bg-surface)", border: "1px solid var(--border-subtle)" }}>
        <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", marginBottom: "12px" }}>
          <strong>LAN QR / PIN Pairing (E2EE)</strong>
          <StageButton variant="primary" onClick={handlePair}>
            Generate Pairing Token
          </StageButton>
        </div>
        {pairing ? (
          <div style={{ display: "flex", gap: "16px", alignItems: "center", flexWrap: "wrap" }}>
            <div
              aria-label="Pairing QR Code"
              style={{
                background: "#ffffff",
                padding: "8px",
                borderRadius: "8px",
                width: "180px",
                height: "180px",
                display: "flex",
                alignItems: "center",
                justifyContent: "center",
              }}
              dangerouslySetInnerHTML={{ __html: pairing.qrSvg }}
            />
            <div style={{ fontFamily: "var(--font-mono)", fontSize: "13px", color: "var(--text-muted)", flex: 1, minWidth: "220px" }}>
              <div>PIN: <strong style={{ color: "var(--text-primary)", fontSize: "20px" }}>{pairing.pinCode}</strong></div>
              <div>FP: {pairing.pubkeyFingerprint}</div>
              <div style={{ wordBreak: "break-all", marginTop: "6px" }}>URI: {pairing.qrUri}</div>
            </div>
          </div>
        ) : (
          <p style={{ margin: 0, color: "var(--text-muted)", fontSize: "13px" }}>
            Click "Generate Pairing Token" to start a 120-second X25519 pairing session.
          </p>
        )}
      </section>

      <section style={{ padding: "16px", borderRadius: "12px", background: "var(--bg-surface)", border: "1px solid var(--border-subtle)" }}>
        <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", marginBottom: "12px", gap: "8px", flexWrap: "wrap" }}>
          <div>
            <strong>Overlay &amp; Display</strong>
            <div style={{ fontSize: "12px", color: "var(--text-muted)", marginTop: "2px" }}>
              {status?.overlayClickThrough ?? true ? "Click-Through Active" : "Click-Through Off"} · Mode: {status?.slideState.overlayMode ?? "Hidden"}
            </div>
          </div>
          <select
            aria-label="Overlay Display"
            value={status?.selectedMonitorId ?? monitors.find((m) => m.isPrimary)?.id ?? ""}
            onChange={(e) => bridge.setOverlayMonitor(e.target.value).then(setStatus).catch((err) => setError(String(err)))}
            style={{
              padding: "6px 10px",
              borderRadius: "8px",
              border: "1px solid var(--border-subtle)",
              background: "var(--bg-stage)",
              color: "var(--text-primary)",
              fontSize: "13px",
            }}
          >
            {monitors.length === 0 ? (
              <option value="">Primary Display</option>
            ) : (
              monitors.map((m) => (
                <option key={m.id} value={m.id}>
                  {m.name} ({m.width}x{m.height}){m.isPrimary ? " ★" : ""}
                </option>
              ))
            )}
          </select>
        </div>
        <div style={{ display: "flex", gap: "8px", flexWrap: "wrap" }}>
          {OVERLAY_MODES.map((mode) => (
            <StageButton
              key={mode}
              variant={status?.slideState.overlayMode === mode ? "primary" : "secondary"}
              onClick={() => bridge.setOverlayMode(mode).then(setStatus).catch((err) => setError(String(err)))}
              style={{ minHeight: "36px", padding: "0 12px", fontSize: "13px" }}
            >
              {mode}
            </StageButton>
          ))}
          <StageButton
            variant="secondary"
            onClick={() => bridge.executeCommand("ClearAnnotations").then(setStatus).catch((err) => setError(String(err)))}
            style={{ minHeight: "36px", padding: "0 12px", fontSize: "13px" }}
          >
            Clear Ink
          </StageButton>
        </div>
      </section>

      <section style={{ padding: "16px", borderRadius: "12px", background: "var(--bg-surface)", border: "1px solid var(--border-subtle)" }}>
        <strong style={{ display: "block", marginBottom: "8px" }}>Trusted Devices</strong>
        {status && status.trustedDevices.length > 0 ? (
          <ul style={{ listStyle: "none", padding: 0, margin: 0, display: "grid", gap: "8px" }}>
            {status.trustedDevices.map((dev) => (
              <li
                key={dev.deviceId}
                style={{
                  display: "flex",
                  justifyContent: "space-between",
                  alignItems: "center",
                  padding: "8px 12px",
                  borderRadius: "8px",
                  border: "1px solid var(--border-subtle)",
                }}
              >
                <div>
                  <div style={{ fontWeight: 600, fontSize: "14px" }}>{dev.deviceName}</div>
                  <div style={{ fontSize: "12px", color: "var(--text-muted)", fontFamily: "var(--font-mono)" }}>
                    {dev.deviceId} · {dev.revoked ? "REVOKED" : "TRUSTED"}
                  </div>
                </div>
                {!dev.revoked && (
                  <StageButton variant="danger" onClick={() => bridge.revokeDevice(dev.deviceId).then(setStatus)}>
                    Revoke
                  </StageButton>
                )}
              </li>
            ))}
          </ul>
        ) : (
          <p style={{ margin: 0, color: "var(--text-muted)", fontSize: "13px" }}>
            No devices paired yet.
          </p>
        )}
      </section>
    </main>
  );
};
