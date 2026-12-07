use crate::{ControlCommand, HostEvent, ProtocolError};
use serde::{Deserialize, Serialize};

/// 2-byte magic header (`SD` = `SlideDeck`).
pub const PROTOCOL_MAGIC: [u8; 2] = [b'S', b'D'];
/// Current wire protocol version.
pub const PROTOCOL_VERSION: u8 = 1;
/// Maximum allowed control frame size (64 KiB) to prevent memory exhaustion.
pub const MAX_CONTROL_FRAME_BYTES: usize = 65_536;

/// Reliable control channel message envelope.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ControlEnvelope {
    Command { seq: u64, command: ControlCommand },
    Event { seq: u64, event: HostEvent },
}

/// Encodes a `ControlEnvelope` with magic + version header + `postcard` payload.
pub fn encode_control_envelope(envelope: &ControlEnvelope) -> Result<Vec<u8>, ProtocolError> {
    let payload =
        postcard::to_allocvec(envelope).map_err(|err| ProtocolError::Codec(err.to_string()))?;
    let total_size = 3 + payload.len();
    if total_size > MAX_CONTROL_FRAME_BYTES {
        return Err(ProtocolError::FrameTooLarge {
            size: total_size,
            max: MAX_CONTROL_FRAME_BYTES,
        });
    }
    let mut out = Vec::with_capacity(total_size);
    out.extend_from_slice(&PROTOCOL_MAGIC);
    out.push(PROTOCOL_VERSION);
    out.extend_from_slice(&payload);
    Ok(out)
}

/// Decodes a `ControlEnvelope`, validating magic, version, and size bounds.
pub fn decode_control_envelope(bytes: &[u8]) -> Result<ControlEnvelope, ProtocolError> {
    if bytes.len() > MAX_CONTROL_FRAME_BYTES {
        return Err(ProtocolError::FrameTooLarge {
            size: bytes.len(),
            max: MAX_CONTROL_FRAME_BYTES,
        });
    }
    if bytes.len() < 4 {
        return Err(ProtocolError::Truncated {
            expected: 4,
            actual: bytes.len(),
        });
    }
    if bytes[0..2] != PROTOCOL_MAGIC {
        return Err(ProtocolError::InvalidMagic);
    }
    if bytes[2] != PROTOCOL_VERSION {
        return Err(ProtocolError::UnsupportedVersion(bytes[2]));
    }
    postcard::from_bytes(&bytes[3..]).map_err(|err| ProtocolError::Codec(err.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BlankMode, OverlayMode, SlideState};

    #[test]
    fn roundtrip_command_envelope() {
        let msg = ControlEnvelope::Command {
            seq: 7,
            command: ControlCommand::ToggleBlank(BlankMode::Black),
        };
        let encoded = encode_control_envelope(&msg).expect("encode should succeed");
        let decoded = decode_control_envelope(&encoded).expect("decode should succeed");
        assert_eq!(decoded, msg);
    }

    #[test]
    fn roundtrip_event_envelope() {
        let msg = ControlEnvelope::Event {
            seq: 11,
            event: HostEvent::SlideStateChanged(SlideState {
                app_name: "PowerPoint".to_string(),
                current_slide: 4,
                total_slides: 20,
                is_presenting: true,
                blank_mode: None,
                overlay_mode: OverlayMode::Laser,
            }),
        };
        let encoded = encode_control_envelope(&msg).expect("encode should succeed");
        let decoded = decode_control_envelope(&encoded).expect("decode should succeed");
        assert_eq!(decoded, msg);
    }

    #[test]
    fn rejects_oversized_frame() {
        let oversized = vec![0u8; MAX_CONTROL_FRAME_BYTES + 1];
        let err = decode_control_envelope(&oversized).expect_err("must reject oversized frame");
        assert!(matches!(err, ProtocolError::FrameTooLarge { .. }));
    }

    #[test]
    fn rejects_wrong_magic_and_version() {
        let bad_magic = [b'X', b'X', PROTOCOL_VERSION, 0x00];
        assert_eq!(
            decode_control_envelope(&bad_magic),
            Err(ProtocolError::InvalidMagic)
        );

        let bad_ver = [PROTOCOL_MAGIC[0], PROTOCOL_MAGIC[1], 99, 0x00];
        assert_eq!(
            decode_control_envelope(&bad_ver),
            Err(ProtocolError::UnsupportedVersion(99))
        );
    }
}
