# Wire Protocol Specification (`rc-protocol` v1)

## 1. Transport Split
1. **Reliable Control Channel (Encrypted Stream):** Length-prefixed frames (`u32` big-endian length + AEAD ciphertext) carrying `ControlEnvelope` (`postcard`-encoded `ControlCommand` or `HostEvent`).
2. **Real-Time Pointer Channel (Encrypted 120 Hz Datagrams):** Compact fixed 22-byte `PointerDatagram` payload wrapped in ChaCha20-Poly1305 AEAD (`+ 16 byte` Poly1305 tag + `12 byte` header/seq).

## 2. Control Envelope Binary Format
```text
+--------+--------+---------+----------------------------------+
| Magic (2B)      | Ver(1B) | Postcard Payload (<= 65536 B)    |
| 0x53 'S' 0x44'D'| 0x01    | ControlCommand / HostEvent       |
+--------+--------+---------+----------------------------------+
```
- **Max Control Frame Size:** `65,536 bytes` (`MAX_CONTROL_FRAME_BYTES`). Frames exceeding this limit are rejected prior to allocation.

## 3. Fixed 22-Byte Pointer Datagram (`PointerDatagram`)
All multi-byte integers/floats are **Little-Endian**:

| Offset | Size | Field | Description |
|---|---|---|---|
| `0..8` | 8 B | `seq: u64` | Monotonic sequence number (RFC 6479 anti-replay) |
| `8..12` | 4 B | `timestamp_us: u32` | Microsecond delta timestamp for 1€ velocity estimation |
| `12..16` | 4 B | `x_norm: f32` | Normalized X `[0.0, 1.0]` |
| `16..20` | 4 B | `y_norm: f32` | Normalized Y `[0.0, 1.0]` |
| `20` | 1 B | `mode: u8` | `0=Hover, 1=Laser, 2=Spotlight, 3=InkDown, 4=InkMove, 5=InkUp` |
| `21` | 1 B | `pressure: u8` | Quantized stylus/touch pressure `0..=255` |

## 4. AEAD Framing (`rc-crypto`)
- **Cipher:** `ChaCha20-Poly1305`
- **Nonce (96-bit / 12 bytes):** `[domain_id (4 bytes) | seq_be (8 bytes)]`
- **Associated Data (AAD):** `[magic (2B) | protocol_version (1B) | channel_id (1B) | seq_be (8B)]`
