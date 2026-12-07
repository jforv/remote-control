# ADR-002: Dual-Channel LAN Transport Behind Trait Ports

## Status
Accepted

## Context
Slide commands, pairing, and speaker notes require reliable ordered delivery, whereas 120 Hz laser pointer and ink coordinates suffer head-of-line blocking if sent over a single TCP stream on lossy Wi-Fi.

## Decision
Define segregated `ControlTransport` (reliable stream) and `DatagramTransport` (unreliable datagram) traits in `rc-network`, backed by QUIC streams + RFC 9221 datagrams (with TCP+UDP fallback).

## Consequences
- **Easier:** Laser pointer remains `< 20 ms` even if a Wi-Fi packet drops; transport implementation is swappable without touching `SessionStateMachine` or `CommandDispatcher`.
- **Harder:** Requires explicit RFC 6479 64-bit sliding window anti-replay on the unreliable datagram channel.
