# Security Policy — SlideDeck Remote

## Supported Versions

| Version | Supported |
|---|---|
| `0.1.x` | Yes |

## Security Architecture
SlideDeck Remote treats local Wi-Fi (LAN) networks as untrusted:
- Ephemeral `X25519` + `HKDF-SHA256` pairing with 120 s TTL QR/PIN tokens
- End-to-end `ChaCha20-Poly1305` AEAD encryption with `RFC 6479` 64-bit sliding-window anti-replay
- Closed `ControlCommand` allowlist (no arbitrary keycodes or shell execution)
- Tauri v2 least-privilege window capabilities

See [THREAT_MODEL.md](docs/security/THREAT_MODEL.md) for the full STRIDE analysis.

## Reporting a Vulnerability
Please **do not** open a public GitHub issue for security vulnerabilities.
Instead, use GitHub's private vulnerability reporting (**Security -> Advisories -> Report a vulnerability**) or contact the maintainer (`@jforv`) directly. We aim to acknowledge reports within 48 hours.
