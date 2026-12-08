use crate::CryptoError;
use getrandom::SysRng;
use rand_core::{Rng, UnwrapErr};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fmt::Write as _;
use x25519_dalek::{EphemeralSecret, PublicKey};

/// Default TTL (in seconds) for a QR/PIN pairing bootstrap token.
pub const DEFAULT_PAIRING_TTL_SECS: u64 = 120;

/// Public pairing metadata encoded into the Host QR code (`slidedeck://pair?...`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PairingBundle {
    pub host_name: String,
    pub host_addr: String,
    pub port: u16,
    pub pin_code: String,
    pub host_public_key: [u8; 32],
    pub pubkey_fingerprint: String,
    pub expires_at_unix: u64,
    pub qr_uri: String,
}

/// Active ephemeral X25519 pairing session on the Host.
pub struct PairingSession {
    secret: EphemeralSecret,
    public_key: PublicKey,
    bundle: PairingBundle,
}

impl PairingSession {
    /// Creates a fresh ephemeral pairing session valid for `ttl_secs`.
    pub fn create(
        host_name: impl Into<String>,
        host_addr: impl Into<String>,
        port: u16,
        now_unix: u64,
        ttl_secs: u64,
    ) -> Self {
        let host_name = host_name.into();
        let host_addr = host_addr.into();
        let mut rng = UnwrapErr(SysRng);
        let secret = EphemeralSecret::random_from_rng(&mut rng);
        let public_key = PublicKey::from(&secret);
        let pub_bytes = public_key.to_bytes();

        let pin_num = rng.next_u32() % 1_000_000;
        let pin_code = format!("{pin_num:06}");

        let mut hasher = Sha256::new();
        hasher.update(pub_bytes);
        let digest = hasher.finalize();
        let mut pubkey_fingerprint = String::with_capacity(16);
        for b in &digest[0..8] {
            let _ = write!(pubkey_fingerprint, "{b:02x}");
        }

        let expires_at_unix = now_unix.saturating_add(ttl_secs);
        let qr_uri = format!(
            "slidedeck://pair?addr={host_addr}:{port}&fp={pubkey_fingerprint}&pin={pin_code}&exp={expires_at_unix}"
        );

        let bundle = PairingBundle {
            host_name,
            host_addr,
            port,
            pin_code,
            host_public_key: pub_bytes,
            pubkey_fingerprint,
            expires_at_unix,
            qr_uri,
        };

        Self {
            secret,
            public_key,
            bundle,
        }
    }

    pub fn bundle(&self) -> &PairingBundle {
        &self.bundle
    }

    pub fn public_key(&self) -> PublicKey {
        self.public_key
    }

    /// Completes X25519 Diffie-Hellman with the peer's ephemeral public key if still within TTL.
    pub fn complete(
        self,
        peer_public_key: [u8; 32],
        now_unix: u64,
    ) -> Result<[u8; 32], CryptoError> {
        if now_unix > self.bundle.expires_at_unix {
            return Err(CryptoError::PairingExpired);
        }
        let peer_pub = PublicKey::from(peer_public_key);
        let shared = self.secret.diffie_hellman(&peer_pub);
        Ok(shared.to_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pairing_session_derives_matching_shared_secret() {
        let host = PairingSession::create("MacBook-Pro", "192.168.1.42", 47890, 1_000, 120);
        assert_eq!(host.bundle().pin_code.len(), 6);
        assert!(host.bundle().qr_uri.starts_with("slidedeck://pair?"));

        let mut rng = UnwrapErr(SysRng);
        let mobile_secret = EphemeralSecret::random_from_rng(&mut rng);
        let mobile_pub = PublicKey::from(&mobile_secret);

        let host_pub = host.public_key();
        let host_shared = host
            .complete(mobile_pub.to_bytes(), 1_050)
            .expect("within TTL");
        let mobile_shared = mobile_secret.diffie_hellman(&host_pub).to_bytes();

        assert_eq!(host_shared, mobile_shared);
    }

    #[test]
    fn pairing_session_rejects_expired_token() {
        let host = PairingSession::create("PC", "10.0.0.2", 47890, 1_000, 120);
        let peer_pub = [7u8; 32];
        let err = host.complete(peer_pub, 1_121).expect_err("must expire");
        assert_eq!(err, CryptoError::PairingExpired);
    }
}
