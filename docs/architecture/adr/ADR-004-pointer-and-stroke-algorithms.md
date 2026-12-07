# ADR-004: Real-Time Pointer, Gesture, FAB & Stroke Algorithms

## Status
Accepted

## Context
Mobile touch/gyro input is noisy, 120 Hz raw ink saturates bandwidth, and the mobile app needs both a draggable Floating Multi-Tool FAB and a multi-touch Gesture-to-Command engine without heap allocations in hot paths.

## Decision
Standardize on:
1. **1€ Filter** (`OneEuroFilter2D`) for laser smoothing.
2. **Madgwick AHRS** for gyro air-mouse orientation.
3. **Ramer–Douglas–Peucker + Catmull–Rom** for ink compression & curve rendering.
4. **Fixed `RingBuffer<T, N>`** for laser trails.
5. **5-slot `GestureRecognizerFsm`**, **Polar `RadialMenuClassifier` + `EdgeSnapSpring`**, and **`VolumeButtonFsm`** behind an Open/Closed **`GestureCommandMapper`**.

## Consequences
- **Easier:** Deterministic `O(1)` hot-path execution, zero GC/allocator jitter, and full testability in pure Rust.
- **Harder:** Filter parameters (`min_cutoff`, `beta`, `debounce_ms`) require empirical tuning per device class.
