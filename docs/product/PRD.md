# Product Requirements Document (PRD) — SlideDeck Remote

## 1. Product Vision
**SlideDeck Remote** turns any iOS or Android phone/tablet into an ultra-low-latency, zero-cloud presentation remote for macOS and Windows hosts over local Wi-Fi—combining a **Floating Multi-Tool FAB**, a **Gesture-to-Command** canvas, **hardware volume-button navigation**, and a **click-through laser/ink/spotlight overlay**.

## 2. Target Personas
1. **Keynote / Stage Presenter:** Walks a dark auditorium; needs eyes-free **volume-button** slide control with haptic confirmation, OLED dark Stage Mode, speaker notes, and a presentation timer.
2. **Educator / Technical Trainer:** Walks the classroom with a tablet or phone, using the **Floating Multi-Tool FAB** (tap or press-drag marking menu) or **Long-Press + Drag** gestures to point with a 1€-smoothed laser, highlight with a spotlight, or draw freehand ink annotations.
3. **Corporate / Offline Presenter:** Connects to an unfamiliar conference-room PC in `< 5 seconds` via **QR pairing** on local Wi-Fi—zero cloud accounts, zero internet dependency.

## 3. Core Functional Requirements
- **FR-1 Zero-Config LAN Discovery & Pairing:** Advertise via mDNS (`_slidedeck._udp.local`) with QR code / 6-digit PIN bootstrap (`slidedeck://pair?...`) for locked-down enterprise Wi-Fi.
- **FR-2 Hybrid Presentation Control:** Universal OS input baseline (PowerPoint, Keynote, Google Slides, Canva, PDF) plus native PowerPoint (Windows COM / macOS AppleScript) and Keynote adapters for slide index/count, speaker notes, and live slide previews.
- **FR-3 Three Mobile Interaction Modes (1-Tap Toggle):**
  - **Hybrid Mode (Default):** Full-screen gesture canvas + collapsible edge-snapping Floating Multi-Tool FAB.
  - **Floating Multi-Tool FAB Mode:** Draggable, edge-snapping radial FAB (Fitts's Law arc + press-drag-release marking menu) for Laser, Spotlight, Ink (+ Undo/Clear), Blank Screen, Air-Mouse, and Volume-Nav toggle.
  - **Pure Gesture-to-Command Mode:** Zero-chrome multi-touch surface (Swipe L/R = Next/Prev, Long-Press+Drag = Laser, 2-Finger Tap = Blank, 2-Finger Swipe L/Down = Undo/Clear Ink, 3-Finger Swipe Up/Down = Start/End).
- **FR-4 Hardware Volume-Button Navigation:** Dedicated deterministic FSM (`180 ms` debounce, `550 ms` long-press) mapping Vol Up = Next, Vol Down = Prev, Long Vol Down = Blank Screen without altering device media volume.
- **FR-5 Click-Through Desktop Overlay:** Transparent, always-on-top, click-through overlay window rendering laser dot + fading trail, spotlight dim mask, and smooth Catmull–Rom freehand ink strokes.

## 4. Non-Functional SLAs
| Metric | Target |
|---|---|
| Slide advance latency (LAN) | `< 15 ms` p95 |
| Laser pointer motion-to-photon | `< 20 ms` p95 @ 60–120 Hz |
| QR pairing time | `< 5 seconds` |
| Reconnect after Wi-Fi roam | `< 1.5 seconds` |
| Idle Desktop Host CPU | `< 1%` |

## 5. Release Phases
- **Phase 0 (Current):** Monorepo scaffold, pure-Rust SOLID crates + unit tests, shared TS packages, Tauri v2 Desktop & Mobile skeletons, full docs & CI.
- **Phase 1 (MVP):** mDNS + QR pairing + E2EE session + Universal HID + native mobile volume plugin + touchpad laser overlay.
- **Phase 2 (Rich Presenter):** Native PowerPoint/Keynote adapters, speaker notes, BLAKE3 LRU slide preview sync, timer, ink & spotlight.
- **Phase 3 (Pro):** Gyroscope/IMU air-mouse (Madgwick AHRS), Android `SYSTEM_ALERT_WINDOW` floating bubble, multi-presenter handoff, code-signed store releases.
