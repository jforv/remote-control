use thiserror::Error;

/// Errors raised during pairing, key derivation, AEAD, or replay validation.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum CryptoError {
    #[error("key derivation failed")]
    KeyDerivationFailed,
    #[error("AEAD encryption failed")]
    EncryptionFailed,
    #[error("AEAD authentication/decryption failed")]
    DecryptionFailed,
    #[error("replay or duplicate packet rejected (seq={0})")]
    ReplayDetected(u64),
    #[error("pairing token expired")]
    PairingExpired,
    #[error("invalid pairing token or URI")]
    InvalidPairingToken,
}
