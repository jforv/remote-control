# STRIDE Threat Model — SlideDeck Remote (Zero-Trust LAN)

## 1. System Overview & Trust Boundaries
- **Data Classification:** Confidential (speaker notes, slide preview thumbnails, pairing tokens).
- **Trust Boundaries:**
  1. `Mobile Device <-> Untrusted Shared Wi-Fi (LAN)`
  2. `Untrusted LAN <-> Desktop Host Network Listener`
  3. `Desktop Host Rust Core <-> Tauri WebView IPC (capabilities/*.json)`
  4. `Desktop Host Core <-> OS Input / COM / AppleScript Adapters`

## 2. STRIDE Analysis

| Category | Threat | Risk | Engineered Mitigation | Verification |
|---|---|---|---|---|
| **Spoofing** | Rogue attendee device connects to host | High | Ephemeral X25519 keypair + 120 s TTL QR/PIN pairing + host approval | `rc-crypto::pairing` TTL & key tests |
| **Tampering** | On-path ARP spoof modifies slide command | High | `ChaCha20-Poly1305` AEAD with AAD binding version, channel, seq | `rc-crypto::cipher` tamper tests |
| **Repudiation** | Unknown source of slide changes | Medium | `SessionAuditSink` logs device ID, command, monotonic seq; 1-click revoke | `rc-network::session` audit tests |
| **Info Disclosure** | Sniffing speaker notes / slide previews | High | End-to-end AEAD encryption; mDNS exposes only pubkey fingerprint | `rc-network` loopback E2EE test |
| **Denial of Service** | 100k/s UDP flood freezes host | High | Dual `TokenBucket` rate limiters + `64 KiB` max frame guard | `rc-algorithms::rate_limiter` & `rc-protocol` tests |
| **Elevation of Privilege** | Compromised client sends `Cmd+Q` / shell | Critical | Closed `ControlCommand` enum allowlist + Tauri v2 least-privilege capabilities | `rc-protocol` enum & `capabilities/*.json` |

## 3. Tauri v2 Capability Isolation
- `apps/desktop/src-tauri/capabilities/default.json`: Scoped strictly to `main` window.
- `apps/desktop/src-tauri/capabilities/overlay.json`: Scoped strictly to `overlay` window with read-only event listening—zero network or presentation command invocation privileges.
