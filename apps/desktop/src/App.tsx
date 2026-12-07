import React, { useEffect, useState } from "react";
import type { HostStatusDto, PairingBundleDto } from "@slidedeck/shared-types";
import { ConnectionBadge, StageButton } from "@slidedeck/ui-kit";
import { TauriHostBridge } from "./services/HostBridgeService.js";

const bridge = new TauriHostBridge();

export const App: React.FC = () => {
  const [status, setStatus] = useState<HostStatusDto | null>(null);
  const [pairing, setPairing] = useState<PairingBundleDto | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    bridge
      .getHostStatus()
      .then(setStatus)
      .catch((err) => setError(String(err)));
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
          <div style={{ fontFamily: "var(--font-mono)", fontSize: "13px", color: "var(--text-muted)" }}>
            <div>PIN: <strong style={{ color: "var(--text-primary)", fontSize: "18px" }}>{pairing.pinCode}</strong></div>
            <div>FP: {pairing.pubkeyFingerprint}</div>
            <div style={{ wordBreak: "break-all" }}>URI: {pairing.qrUri}</div>
          </div>
        ) : (
          <p style={{ margin: 0, color: "var(--text-muted)", fontSize: "13px" }}>
            Click "Generate Pairing Token" to start a 120-second X25519 pairing session.
          </p>
        )}
      </section>
    </main>
  );
};
