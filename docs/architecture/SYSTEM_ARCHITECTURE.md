# System Architecture — SlideDeck Remote

## 1. Hexagonal (Ports & Adapters) & SOLID Design
All business logic, cryptography, DSP algorithms, protocol codecs, and state machines live in pure-Rust crates (`crates/*`) with **zero** dependencies on Tauri, UI frameworks, or OS windowing APIs.

- **Single Responsibility:** Each crate owns one bounded context (`rc-protocol`, `rc-crypto`, `rc-algorithms`, `rc-presentation`, `rc-network`, `rc-overlay`).
- **Open / Closed:** New presentation apps implement `PresentationAdapter` and register into `AdapterRegistry` without touching `CommandDispatcher`. New gestures/tools are added in `GestureCommandMapper` tables.
- **Liskov Substitution:** Every `PresentationAdapter` declares `AdapterCapabilities` bitflags and returns typed `UnsupportedCapability` errors instead of panicking.
- **Interface Segregation:** Narrow traits (`SlideNavigator`, `SlideInspector`, `OverlayPort`, `PacketCipher`, `DiscoveryAdvertiser`, `DiscoveryBrowser`, `OverlayRenderer`).
- **Dependency Inversion:** `CommandDispatcher` and `SessionStateMachine` depend strictly on trait ports; concrete OS/socket/Tauri implementations are wired at the composition roots (`apps/desktop/src-tauri` and `apps/mobile/src-tauri`).

## 2. C4 Container Diagram

```mermaid
flowchart LR
    subgraph Mobile["Mobile Controller (apps/mobile - Tauri v2 iOS/Android)"]
        MUI["Stage-Mode UI + FloatingMultiToolFab + GestureCanvas"]
        MVol["Volume Button FSM & Haptics"]
        MIMU["1-Euro / Madgwick / Gesture FSM"]
        MNet["Network Client (rc-network + rc-crypto)"]
        MUI --> MIMU
        MVol --> MNet
        MIMU --> MNet
    end

    subgraph LAN["Local Wi-Fi / LAN (Zero Cloud)"]
        MDNS["mDNS / DNS-SD (_slidedeck._udp.local)"]
        CTRL["Encrypted Reliable Control Channel"]
        RT["Encrypted 120Hz Pointer Datagrams"]
    end

    subgraph Desktop["Desktop Host (apps/desktop - Tauri v2 macOS/Windows)"]
        DNet["Network Host (rc-network + rc-crypto)"]
        DDisp["CommandDispatcher & SessionStateMachine"]
        DReg["AdapterRegistry (Universal + Native COM/OSA)"]
        DOvr["OverlayScene + Click-Through Overlay Window"]
        DUI["Tray & QR Pairing UI"]
        DNet --> DDisp
        DDisp --> DReg
        DDisp --> DOvr
        DNet --> DUI
    end

    MNet <--> MDNS
    MDNS <--> DNet
    MNet <--> CTRL
    CTRL <--> DNet
    MNet --> RT
    RT --> DNet
```

## 3. Algorithm Selection Matrix

| Task | Algorithm / Data Structure | Complexity | Crate |
|---|---|---|---|
| Laser pointer smoothing | **1€ Filter** (adaptive cutoff) | `O(1)` time & space | `rc-algorithms::one_euro` |
| Air-mouse orientation | **Madgwick AHRS** quaternion filter | `O(1)` per tick | `rc-algorithms::madgwick` |
| Ink compression & curves | **Ramer–Douglas–Peucker** + **Catmull–Rom** | `O(n log n)` / `O(1)` | `rc-algorithms::stroke` |
| Laser fading trail | **Fixed-capacity `RingBuffer<T, N>`** | `O(1)` 0-alloc | `rc-algorithms::ring_buffer` |
| Multi-touch gestures | **5-slot Deterministic FSM** + polar cones | `O(1)` per event | `rc-algorithms::gesture_fsm` |
| Radial FAB marking menu | **Polar Sector Quantizer** + hysteresis | `O(1)` | `rc-algorithms::radial_fab` |
| FAB edge docking | **Critically Damped Analytical Spring** | `O(1)` per frame | `rc-algorithms::radial_fab` |
| Gesture/FAB/Vol mapping | **Open/Closed Strategy Map** | `O(1)` lookup | `rc-algorithms::gesture_mapper` |
| Volume button nav | **Debounce + Long-Press FSM** | `O(1)` | `rc-algorithms::volume_fsm` |
| Flood / DoS protection | **Token Bucket Rate Limiter** | `O(1)` | `rc-algorithms::rate_limiter` |
| Datagram anti-replay | **RFC 6479 64-bit Sliding Bitmap** | `O(1)` | `rc-crypto::replay` |
| Slide preview dedup | **BLAKE3 Hash + `O(1)` LRU Cache** | `O(1)` cache hit | `rc-presentation::preview_cache` |
