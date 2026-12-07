# SlideDeck Remote

A cross-platform, zero-cloud LAN presentation controller built on a shared **Rust** core and **Tauri v2** delivery shells for **macOS / Windows** (Desktop Host) and **iOS / Android** (Mobile / Tablet Controller).

## Key Features
- **Zero-Cloud LAN Control:** mDNS discovery + QR/PIN pairing with end-to-end encryption (`X25519` + `HKDF-SHA256` + `ChaCha20-Poly1305` + `RFC 6479` anti-replay).
- **Hybrid Presentation Control:** Universal OS input baseline (works with PowerPoint, Keynote, Google Slides, Canva, PDF) + native adapters for PowerPoint & Keynote.
- **Floating Multi-Tool FAB & Gesture-to-Command:** Switch seamlessly between a draggable edge-snapping radial Multi-Tool FAB (tap or press-drag marking menu), full-screen multi-touch Gesture Canvas, or Hybrid mode.
- **Hardware Volume-Button Navigation:** Eyes-free slide advancing with deterministic debounce & long-press FSM.
- **Real-Time Click-Through Overlay:** 1€-filtered laser pointer, fading trail ring buffer, spotlight dim mask, and RDP/Catmull–Rom freehand ink annotations.

## Workspace Layout
```text
crates/
  rc-protocol       # Allowlisted ControlCommand enum, 22-byte PointerDatagram, postcard codec
  rc-crypto         # X25519 pairing, HKDF-SHA256, ChaCha20-Poly1305 AEAD, RFC 6479 ReplayWindow
  rc-algorithms     # 1€ Filter, Madgwick AHRS, RDP+Catmull-Rom, RingBuffer, Volume/Gesture/FAB FSMs, TokenBucket
  rc-presentation   # SOLID PresentationAdapter traits, AdapterRegistry, CommandDispatcher, BLAKE3 LRU cache
  rc-network        # Transport/Discovery ports, SessionStateMachine, encrypted framing
  rc-overlay        # OverlayScene (laser/spotlight/ink state) & OverlayRenderer trait
packages/
  shared-types      # TypeScript DTOs mirroring rc-protocol
  ui-kit            # OLED Stage-Mode design tokens, FloatingMultiToolFab, GestureCanvas
apps/
  desktop           # Tauri v2 macOS/Windows Host + transparent click-through overlay
  mobile            # Tauri v2 iOS/Android Stage-Mode Controller
docs/               # PRD, System Architecture, ADRs, Wire Protocol, STRIDE Threat Model, Design System, Backlog
```

## Quick Verification
```bash
pnpm install
pnpm typecheck
pnpm build
pnpm test
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```
