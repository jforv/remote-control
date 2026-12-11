# SlideDeck Remote — Sprint Task Backlog

## Epic 1: Workspace, Core Domain & Tauri v2 Scaffold (Phase 0 — Completed)
- [x] **Task 1.1:** Initialize Cargo workspace (`Cargo.toml`), `pnpm` monorepo, `.editorconfig`, CI workflow.
- [x] **Task 1.2:** Implement `rc-protocol` (closed `ControlCommand` enum, 22-byte `PointerDatagram`, `postcard` codec).
- [x] **Task 1.3:** Implement `rc-crypto` (`X25519` + `HKDF-SHA256`, `ChaCha20-Poly1305`, `RFC 6479` 64-bit replay window).
- [x] **Task 1.4:** Implement `rc-algorithms` (`OneEuroFilter2D`, `MadgwickAhrs`, `decimate_rdp`, `catmull_rom_chain`, `RingBuffer`, `VolumeButtonFsm`, `GestureRecognizerFsm`, `RadialMenuClassifier`, `EdgeSnapSpring`, `GestureCommandMapper`, `TokenBucket`).
- [x] **Task 1.5:** Implement `rc-presentation`, `rc-network`, and `rc-overlay` with SOLID trait ports & unit/integration tests.
- [x] **Task 1.6:** Build `@slidedeck/shared-types` and `@slidedeck/ui-kit` (`FloatingMultiToolFab`, `GestureCanvas`, `StageButton`, `ConnectionBadge`).
- [x] **Task 1.7:** Scaffold `apps/desktop` (main + click-through `overlay.html`) and `apps/mobile` (Stage-Mode controller + OOP services).

---

## Epic 2: LAN Discovery & E2EE Pairing Transport
- [x] **Task 2.1:** Implement `MdnsAdvertiser` & `MdnsBrowser` (`mdns-sd` crate) behind `rc-network::ports::DiscoveryAdvertiser/Browser`.
  - *AC:* Desktop advertises `_slidedeck._udp.local`; Mobile discovers host IP/port/pubkey fingerprint within 2 s on local subnet.
- [x] **Task 2.2:** Implement QR Code generator (Desktop Host UI) & camera QR scanner (Mobile UI) parsing `slidedeck://pair?...` URIs.
  - *AC:* Scanning QR populates `PairingSession` and triggers handshake without mDNS dependency.
- [x] **Task 2.3:** Implement QUIC (`quinn`) + RFC 9221 datagram transport adapters (with TCP+UDP fallback) wired to `SessionStateMachine`.
  - *AC:* Encrypted control frames & 120 Hz datagrams pass end-to-end over localhost & LAN.
- [x] **Task 2.4:** Persist trusted paired device public keys in OS keychain/keystore with 1-click revoke in Host tray.
  - *AC:* Revoked device IDs are immediately rejected by `SessionStateMachine`.

## Epic 3: Universal Slide Control & Hardware Volume Buttons
- [x] **Task 3.1:** Implement macOS `CGEvent` and Windows `SendInput` backends in `UniversalHidAdapter`.
  - *AC:* `NextSlide`/`PrevSlide`/`ToggleBlank` advance PowerPoint, Keynote, Google Slides, and PDF viewers in `< 15 ms`.
- [x] **Task 3.2:** Build Tauri v2 mobile Swift plugin (`AVAudioSession` volume observer) for iOS hardware volume-button capture.
  - *AC:* Pressing Vol Up/Down emits `VolumeKeyEvent` to `VolumeButtonFsm` without showing system volume HUD.
- [x] **Task 3.3:** Build Tauri v2 mobile Kotlin plugin (`KeyEvent` intercept) for Android hardware volume-button capture + haptics.
  - *AC:* Vol Up/Down triggers slide navigation + distinct haptic tick even when screen is dimmed.
- [x] **Task 3.4:** Add `InteractionMode` persistence & custom gesture remapping UI backed by `GestureCommandMapper`.
  - *AC:* User can switch `Hybrid` / `FAB Only` / `Gestures Only` and remap swipes with immediate effect.

## Epic 4: Click-Through Laser, Ink & Spotlight Overlay
- [ ] **Task 4.1:** Configure Desktop `overlay` window with OS click-through (`set_ignore_cursor_events(true)`), multi-monitor bounds selector, and `always_on_top`.
  - *AC:* Mouse clicks pass straight through to underlying presentation app on macOS and Windows.
- [ ] **Task 4.2:** Stream 120 Hz `PointerDatagram` from Mobile `GestureCanvas` / `FloatingMultiToolFab` to Desktop `OverlayScene`.
  - *AC:* End-to-end laser motion-to-photon latency measures `< 20 ms` p95.
- [ ] **Task 4.3:** Render fading laser trail (`RingBuffer<TrailPoint, 32>`), spotlight dim mask, and Catmull–Rom ink strokes on `overlay.tsx`.
  - *AC:* Smooth 60–120 fps rendering with zero memory growth over a 60-minute talk.

## Epic 5: Native PowerPoint & Keynote Integration
- [ ] **Task 5.1:** Implement Windows COM PowerPoint adapter (`windows-rs`) implementing `SlideNavigator` + `SlideInspector`.
  - *AC:* Reads current slide index, total slides, speaker notes, and exports slide PNGs.
- [ ] **Task 5.2:** Implement macOS AppleScript/ScriptingBridge adapters for Keynote & PowerPoint.
  - *AC:* Reads slide index, total slides, and speaker notes from active Keynote/PowerPoint deck.
- [ ] **Task 5.3:** Wire `SlidePreviewCache` (BLAKE3 + LRU) over encrypted control channel to Mobile preview & notes tabs.
  - *AC:* Revisiting a slide transmits 0 image bytes; speaker notes render in `< 50 ms`.

## Epic 6: Air-Mouse IMU, Hardening & Release
- [ ] **Task 6.1:** Stream mobile gyroscope/accelerometer into `MadgwickAhrs` for wrist-aimed Air-Mouse laser mode.
- [ ] **Task 6.2:** Optional Android `SYSTEM_ALERT_WINDOW` floating FAB bubble service.
- [ ] **Task 6.3:** Fuzz `rc-protocol::decode` and `rc-crypto::open` with `cargo-fuzz` (zero panics on arbitrary bytes).
- [ ] **Task 6.4:** Configure Apple Notarization, Windows Authenticode signing, TestFlight, and Google Play Internal tracks.
