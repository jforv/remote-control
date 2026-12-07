use crate::{PointerMode, ProtocolError};

/// Fixed binary byte length of a serialized `PointerDatagram`.
pub const POINTER_DATAGRAM_BYTES: usize = 22;

/// Compact 120 Hz pointer / laser / ink datagram.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PointerDatagram {
    pub seq: u64,
    pub timestamp_us: u32,
    pub x_norm: f32,
    pub y_norm: f32,
    pub mode: PointerMode,
    pub pressure: u8,
}

impl PointerDatagram {
    /// Encodes the datagram into a fixed 22-byte little-endian array.
    pub fn encode_fixed(&self) -> [u8; POINTER_DATAGRAM_BYTES] {
        let mut buf = [0u8; POINTER_DATAGRAM_BYTES];
        buf[0..8].copy_from_slice(&self.seq.to_le_bytes());
        buf[8..12].copy_from_slice(&self.timestamp_us.to_le_bytes());
        buf[12..16].copy_from_slice(&self.x_norm.to_le_bytes());
        buf[16..20].copy_from_slice(&self.y_norm.to_le_bytes());
        buf[20] = self.mode as u8;
        buf[21] = self.pressure;
        buf
    }

    /// Decodes a fixed 22-byte little-endian slice into a `PointerDatagram`.
    pub fn decode_fixed(bytes: &[u8]) -> Result<Self, ProtocolError> {
        if bytes.len() < POINTER_DATAGRAM_BYTES {
            return Err(ProtocolError::Truncated {
                expected: POINTER_DATAGRAM_BYTES,
                actual: bytes.len(),
            });
        }
        let seq =
            u64::from_le_bytes(
                bytes[0..8]
                    .try_into()
                    .map_err(|_| ProtocolError::Truncated {
                        expected: 8,
                        actual: bytes.len(),
                    })?,
            );
        let timestamp_us =
            u32::from_le_bytes(
                bytes[8..12]
                    .try_into()
                    .map_err(|_| ProtocolError::Truncated {
                        expected: 12,
                        actual: bytes.len(),
                    })?,
            );
        let x_norm =
            f32::from_le_bytes(
                bytes[12..16]
                    .try_into()
                    .map_err(|_| ProtocolError::Truncated {
                        expected: 16,
                        actual: bytes.len(),
                    })?,
            );
        let y_norm =
            f32::from_le_bytes(
                bytes[16..20]
                    .try_into()
                    .map_err(|_| ProtocolError::Truncated {
                        expected: 20,
                        actual: bytes.len(),
                    })?,
            );
        let mode = PointerMode::from_u8(bytes[20])?;
        let pressure = bytes[21];

        Ok(Self {
            seq,
            timestamp_us,
            x_norm,
            y_norm,
            mode,
            pressure,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_fixed_datagram() {
        let dg = PointerDatagram {
            seq: 42_000,
            timestamp_us: 123_456,
            x_norm: 0.42,
            y_norm: 0.77,
            mode: PointerMode::Laser,
            pressure: 200,
        };
        let encoded = dg.encode_fixed();
        assert_eq!(encoded.len(), POINTER_DATAGRAM_BYTES);
        let decoded = PointerDatagram::decode_fixed(&encoded).expect("decode should succeed");
        assert_eq!(decoded, dg);
    }

    #[test]
    fn rejects_truncated_datagram() {
        let err = PointerDatagram::decode_fixed(&[0u8; 10]).expect_err("must reject short slice");
        assert_eq!(
            err,
            ProtocolError::Truncated {
                expected: POINTER_DATAGRAM_BYTES,
                actual: 10
            }
        );
    }

    #[test]
    fn rejects_invalid_mode() {
        let mut bytes = [0u8; POINTER_DATAGRAM_BYTES];
        bytes[20] = 99;
        let err = PointerDatagram::decode_fixed(&bytes).expect_err("must reject bad mode");
        assert_eq!(err, ProtocolError::InvalidPointerMode(99));
    }
}
