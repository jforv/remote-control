use rc_crypto::CryptoError;
use rc_protocol::ProtocolError;
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum NetworkError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("protocol error: {0}")]
    Protocol(#[from] ProtocolError),
    #[error("crypto error: {0}")]
    Crypto(#[from] CryptoError),
    #[error("invalid session state transition from {from} on {action}")]
    InvalidTransition {
        from: &'static str,
        action: &'static str,
    },
    #[error("rate limit exceeded on {0} channel")]
    RateLimited(&'static str),
    #[error("session revoked")]
    SessionRevoked,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiscoveredHost {
    pub host_name: String,
    pub addr: String,
    pub port: u16,
    pub pubkey_fingerprint: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuditEvent {
    pub device_id: String,
    pub action: String,
    pub seq: u64,
    pub timestamp_unix: u64,
}

pub trait DiscoveryAdvertiser: Send + Sync {
    fn advertise(&self, host: &DiscoveredHost) -> Result<(), NetworkError>;
    fn stop(&self) -> Result<(), NetworkError>;
}

pub trait DiscoveryBrowser: Send + Sync {
    fn snapshot(&self) -> Vec<DiscoveredHost>;
}

pub trait ControlTransport: Send + Sync {
    fn send_bytes(&self, frame: &[u8]) -> Result<(), NetworkError>;
}

pub trait DatagramTransport: Send + Sync {
    fn send_datagram(&self, bytes: &[u8]) -> Result<(), NetworkError>;
}

pub trait SessionAuditSink: Send + Sync {
    fn record(&self, event: AuditEvent);
}
