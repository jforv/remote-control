# ADR-005: Zero-Trust LAN Pairing & E2EE Session Security

## Status
Accepted

## Context
Conference and university Wi-Fi networks are untrusted L2 subnets where arbitrary peers can sniff or inject traffic.

## Decision
Bootstrap trust via short-lived (120 s) QR code / 6-digit SAS PIN pairing, derive directional `ChaCha20-Poly1305` keys via `X25519` + `HKDF-SHA256`, enforce `RFC 6479` anti-replay on datagrams, and restrict network commands to a closed `ControlCommand` enum allowlist.

## Consequences
- **Easier:** Confidentiality for speaker notes/previews, immunity to arbitrary keystroke/shell injection, and instant device revocation.
- **Harder:** Requires presenters to scan a QR code or enter a 6-digit PIN once per pairing.
