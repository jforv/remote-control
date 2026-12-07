use crate::NetworkError;
use rc_crypto::PacketCipher;
use rc_protocol::MAX_CONTROL_FRAME_BYTES;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

const CHANNEL_CONTROL: u8 = 1;

fn build_aad(seq: u64) -> [u8; 12] {
    let mut aad = [0u8; 12];
    aad[0..2].copy_from_slice(&rc_protocol::PROTOCOL_MAGIC);
    aad[2] = rc_protocol::PROTOCOL_VERSION;
    aad[3] = CHANNEL_CONTROL;
    aad[4..12].copy_from_slice(&seq.to_be_bytes());
    aad
}

/// Encrypts `plaintext` with `cipher` and writes `[seq_be (8B) | len_be (4B) | ciphertext]`.
pub async fn send_encrypted_frame<W: AsyncWrite + Unpin>(
    writer: &mut W,
    cipher: &dyn PacketCipher,
    seq: u64,
    plaintext: &[u8],
) -> Result<(), NetworkError> {
    if plaintext.len() > MAX_CONTROL_FRAME_BYTES {
        return Err(NetworkError::Protocol(
            rc_protocol::ProtocolError::FrameTooLarge {
                size: plaintext.len(),
                max: MAX_CONTROL_FRAME_BYTES,
            },
        ));
    }
    let aad = build_aad(seq);
    let ct = cipher.seal(seq, &aad, plaintext)?;
    let len = u32::try_from(ct.len()).map_err(|_| {
        NetworkError::Protocol(rc_protocol::ProtocolError::FrameTooLarge {
            size: ct.len(),
            max: MAX_CONTROL_FRAME_BYTES,
        })
    })?;

    writer.write_all(&seq.to_be_bytes()).await?;
    writer.write_all(&len.to_be_bytes()).await?;
    writer.write_all(&ct).await?;
    writer.flush().await?;
    Ok(())
}

/// Reads `[seq_be (8B) | len_be (4B) | ciphertext]`, bounds-checks length, and decrypts.
pub async fn recv_encrypted_frame<R: AsyncRead + Unpin>(
    reader: &mut R,
    cipher: &dyn PacketCipher,
) -> Result<(u64, Vec<u8>), NetworkError> {
    let mut header = [0u8; 12];
    reader.read_exact(&mut header).await?;
    let seq = u64::from_be_bytes(header[0..8].try_into().unwrap_or([0; 8]));
    let len = u32::from_be_bytes(header[8..12].try_into().unwrap_or([0; 4])) as usize;

    // Account for 16-byte Poly1305 tag overhead
    if len > MAX_CONTROL_FRAME_BYTES + 32 {
        return Err(NetworkError::Protocol(
            rc_protocol::ProtocolError::FrameTooLarge {
                size: len,
                max: MAX_CONTROL_FRAME_BYTES + 32,
            },
        ));
    }

    let mut ct = vec![0u8; len];
    reader.read_exact(&mut ct).await?;
    let aad = build_aad(seq);
    let pt = cipher.open(seq, &aad, &ct)?;
    Ok((seq, pt))
}
