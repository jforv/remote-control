use crate::CryptoError;
use chacha20poly1305::{
    aead::{Aead, KeyInit, Payload},
    ChaCha20Poly1305, Nonce,
};
use hkdf::Hkdf;
use sha2::Sha256;

/// Peer role for domain-separated directional AEAD keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Host,
    Mobile,
}

/// Segregated encryption/decryption port (DIP/ISP).
pub trait PacketCipher: Send + Sync {
    fn seal(&self, seq: u64, aad: &[u8], plaintext: &[u8]) -> Result<Vec<u8>, CryptoError>;
    fn open(&self, seq: u64, aad: &[u8], ciphertext: &[u8]) -> Result<Vec<u8>, CryptoError>;
}

/// Authenticated `ChaCha20-Poly1305` cipher with HKDF-SHA256 directional keys.
pub struct ChaCha20Poly1305Cipher {
    tx: ChaCha20Poly1305,
    rx: ChaCha20Poly1305,
    tx_domain: [u8; 4],
    rx_domain: [u8; 4],
}

impl ChaCha20Poly1305Cipher {
    /// Derives directional `tx`/`rx` keys from an X25519 shared secret and session salt.
    pub fn from_shared_secret(
        shared_secret: &[u8; 32],
        session_salt: &[u8],
        role: Role,
    ) -> Result<Self, CryptoError> {
        let hk = Hkdf::<Sha256>::new(Some(session_salt), shared_secret);
        let mut host_to_mobile = [0u8; 32];
        let mut mobile_to_host = [0u8; 32];

        hk.expand(b"slidedeck-v1-h2m", &mut host_to_mobile)
            .map_err(|_| CryptoError::KeyDerivationFailed)?;
        hk.expand(b"slidedeck-v1-m2h", &mut mobile_to_host)
            .map_err(|_| CryptoError::KeyDerivationFailed)?;

        let (tx_key, rx_key, tx_domain, rx_domain) = match role {
            Role::Host => (host_to_mobile, mobile_to_host, *b"H2M1", *b"M2H1"),
            Role::Mobile => (mobile_to_host, host_to_mobile, *b"M2H1", *b"H2M1"),
        };

        Ok(Self {
            tx: ChaCha20Poly1305::new(&tx_key.into()),
            rx: ChaCha20Poly1305::new(&rx_key.into()),
            tx_domain,
            rx_domain,
        })
    }

    fn build_nonce(domain: [u8; 4], seq: u64) -> [u8; 12] {
        let mut nonce = [0u8; 12];
        nonce[0..4].copy_from_slice(&domain);
        nonce[4..12].copy_from_slice(&seq.to_be_bytes());
        nonce
    }
}

impl PacketCipher for ChaCha20Poly1305Cipher {
    fn seal(&self, seq: u64, aad: &[u8], plaintext: &[u8]) -> Result<Vec<u8>, CryptoError> {
        let nonce_bytes = Self::build_nonce(self.tx_domain, seq);
        let nonce = Nonce::from(nonce_bytes);
        self.tx
            .encrypt(
                &nonce,
                Payload {
                    msg: plaintext,
                    aad,
                },
            )
            .map_err(|_| CryptoError::EncryptionFailed)
    }

    fn open(&self, seq: u64, aad: &[u8], ciphertext: &[u8]) -> Result<Vec<u8>, CryptoError> {
        let nonce_bytes = Self::build_nonce(self.rx_domain, seq);
        let nonce = Nonce::from(nonce_bytes);
        self.rx
            .decrypt(
                &nonce,
                Payload {
                    msg: ciphertext,
                    aad,
                },
            )
            .map_err(|_| CryptoError::DecryptionFailed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn directional_seal_and_open_roundtrip() {
        let secret = [42u8; 32];
        let salt = b"pair-session-1";
        let host = ChaCha20Poly1305Cipher::from_shared_secret(&secret, salt, Role::Host)
            .expect("host cipher");
        let mobile = ChaCha20Poly1305Cipher::from_shared_secret(&secret, salt, Role::Mobile)
            .expect("mobile cipher");

        let aad = b"SD\x01\x01\x00\x00\x00\x00\x00\x00\x00\x01";
        let ct = mobile
            .seal(1, aad, b"next-slide")
            .expect("encrypt should succeed");
        let pt = host.open(1, aad, &ct).expect("decrypt should succeed");
        assert_eq!(pt, b"next-slide");
    }

    #[test]
    fn rejects_tampered_ciphertext_or_aad() {
        let secret = [9u8; 32];
        let host =
            ChaCha20Poly1305Cipher::from_shared_secret(&secret, b"salt", Role::Host).expect("host");
        let mobile = ChaCha20Poly1305Cipher::from_shared_secret(&secret, b"salt", Role::Mobile)
            .expect("mobile");

        let mut ct = mobile.seal(5, b"aad-good", b"secret-notes").expect("seal");
        assert_eq!(
            host.open(5, b"aad-wrong", &ct),
            Err(CryptoError::DecryptionFailed)
        );
        ct[0] ^= 0xFF;
        assert_eq!(
            host.open(5, b"aad-good", &ct),
            Err(CryptoError::DecryptionFailed)
        );
    }

    #[test]
    fn fuzz_smoke_arbitrary_ciphertext_and_pairing_uri_never_panic() {
        use crate::{parse_pairing_uri, ReplayWindow};

        let host = ChaCha20Poly1305Cipher::from_shared_secret(&[7u8; 32], b"fuzz", Role::Host)
            .expect("host");
        let mut window = ReplayWindow::new();
        let mut seed = 0xD1B5_4A32_D192_ED03u64;
        let mut buf = Vec::with_capacity(256);

        for iter in 0..5_000usize {
            buf.clear();
            let len = iter % 257;
            for _ in 0..len {
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                buf.push((seed & 0xFF) as u8);
            }
            let seq = seed;
            let _ = host.open(seq, b"SD\x01\x01", &buf);
            let _ = window.check_and_accept(seq);
            let lossy = String::from_utf8_lossy(&buf);
            let _ = parse_pairing_uri(&lossy);
        }
    }
}
