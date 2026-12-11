use crate::CryptoError;
use getrandom::SysRng;
use rand_core::{Rng, UnwrapErr};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fmt::Write as _;
use subtle::ConstantTimeEq;
use x25519_dalek::{EphemeralSecret, PublicKey};

/// Default `TTL` (in seconds) for a `QR`/`PIN` pairing bootstrap token.
pub const DEFAULT_PAIRING_TTL_SECS: u64 = 120;

/// Public pairing metadata encoded into the Host `QR` code (`slidedeck://pair?...`).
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

/// Validated parameters parsed from a `slidedeck://pair?...` `QR` URI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PairingUriParams {
    pub addr: String,
    pub port: u16,
    pub pubkey_fingerprint: String,
    pub pin_code: String,
    pub expires_at_unix: u64,
}

/// Parses and validates a `slidedeck://pair?addr=<host>:<port>&fp=<16hex>&pin=<6digits>&exp=<unix>` URI.
pub fn parse_pairing_uri(uri: &str) -> Result<PairingUriParams, CryptoError> {
    let query = uri
        .strip_prefix("slidedeck://pair?")
        .ok_or(CryptoError::InvalidPairingToken)?;

    let mut addr_port: Option<&str> = None;
    let mut fp: Option<&str> = None;
    let mut pin: Option<&str> = None;
    let mut exp: Option<&str> = None;

    for pair in query.split('&') {
        let (k, v) = pair
            .split_once('=')
            .ok_or(CryptoError::InvalidPairingToken)?;
        match k {
            "addr" => addr_port = Some(v),
            "fp" => fp = Some(v),
            "pin" => pin = Some(v),
            "exp" => exp = Some(v),
            _ => {}
        }
    }

    let (host, port_str) = addr_port
        .and_then(|ap| ap.rsplit_once(':'))
        .ok_or(CryptoError::InvalidPairingToken)?;
    if host.is_empty() {
        return Err(CryptoError::InvalidPairingToken);
    }
    let port: u16 = port_str
        .parse()
        .map_err(|_| CryptoError::InvalidPairingToken)?;

    let fp_str = fp.ok_or(CryptoError::InvalidPairingToken)?;
    if fp_str.len() != 16 || !fp_str.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(CryptoError::InvalidPairingToken);
    }

    let pin_str = pin.ok_or(CryptoError::InvalidPairingToken)?;
    if pin_str.len() != 6 || !pin_str.bytes().all(|b| b.is_ascii_digit()) {
        return Err(CryptoError::InvalidPairingToken);
    }

    let expires_at_unix: u64 = exp
        .ok_or(CryptoError::InvalidPairingToken)?
        .parse()
        .map_err(|_| CryptoError::InvalidPairingToken)?;

    Ok(PairingUriParams {
        addr: host.to_string(),
        port,
        pubkey_fingerprint: fp_str.to_string(),
        pin_code: pin_str.to_string(),
        expires_at_unix,
    })
}

/// Active ephemeral `X25519` pairing session on the Host.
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

    /// Constant-time `PIN` verification.
    pub fn verify_pin(&self, candidate: &str) -> bool {
        let expected = self.bundle.pin_code.as_bytes();
        let provided = candidate.as_bytes();
        expected.len() == provided.len() && bool::from(expected.ct_eq(provided))
    }

    /// Completes `X25519` Diffie-Hellman with the peer's ephemeral public key if still within `TTL`.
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
        let host = PairingSession::create("MacBook", "192.168.1.42", 47890, 1_000, 120);
        assert_eq!(host.bundle().pin_code.len(), 6);
        assert!(host.bundle().qr_uri.starts_with("slidedeck://pair?"));
        assert!(host.verify_pin(&host.bundle().pin_code));
        assert!(!host.verify_pin("000000"));
        assert!(!host.verify_pin("123"));

        let parsed = parse_pairing_uri(&host.bundle().qr_uri).expect("valid QR URI");
        assert_eq!(parsed.addr, "192.168.1.42");
        assert_eq!(parsed.port, 47890);
        assert_eq!(parsed.pin_code, host.bundle().pin_code);
        assert_eq!(parsed.pubkey_fingerprint, host.bundle().pubkey_fingerprint);
        assert_eq!(parsed.expires_at_unix, 1_120);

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

    #[test]
    fn parse_pairing_uri_rejects_malformed_inputs() {
        assert_eq!(
            parse_pairing_uri("https://example.com"),
            Err(CryptoError::InvalidPairingToken)
        );
        assert_eq!(
            parse_pairing_uri("slidedeck://pair?addr=10.0.0.1:47890&fp=short&pin=123456&exp=100"),
            Err(CryptoError::InvalidPairingToken)
        );
        assert_eq!(
            parse_pairing_uri(
                "slidedeck://pair?addr=10.0.0.1:47890&fp=0123456789abcdef&pin=abc123&exp=100"
            ),
            Err(CryptoError::InvalidPairingToken)
        );
    }
}
