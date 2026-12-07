# ADR-001: Unified Rust Cargo Workspace + Dual Tauri v2 Delivery Shells

## Status
Accepted

## Context
We need a desktop host (macOS, Windows) and a mobile/tablet controller (iOS, Android) sharing protocol codecs, E2EE cryptography, and real-time DSP algorithms, while keeping OS-specific input injection and mobile sensor/volume hooks isolated.

## Decision
Use a single Cargo workspace (`crates/*`) paired with two thin Tauri v2 applications (`apps/desktop` and `apps/mobile`) in a `pnpm` monorepo (`packages/*`, `apps/*`).

## Consequences
- **Easier:** Zero protocol drift between host and mobile; `cargo test --workspace` verifies shared crypto, protocol, and DSP algorithms on every commit; desktop never bundles mobile camera/IMU code and mobile never bundles desktop HID/COM code.
- **Harder:** Requires maintaining both `tauri.conf.json` files and platform-specific mobile plugins (Swift/Kotlin) in later epics.
