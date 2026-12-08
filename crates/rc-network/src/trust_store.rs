use crate::NetworkError;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::RwLock;

/// Persisted metadata for a paired mobile controller device.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrustedDevice {
    pub device_id: String,
    pub device_name: String,
    pub pubkey_fingerprint: String,
    pub paired_at_unix: u64,
    pub revoked: bool,
}

/// Segregated trust & revocation store port (DIP/ISP).
pub trait TrustedDeviceStore: Send + Sync {
    fn is_revoked(&self, device_id: &str) -> bool;
    fn trust_device(&self, device: TrustedDevice) -> Result<(), NetworkError>;
    fn revoke_device(&self, device_id: &str) -> Result<(), NetworkError>;
    fn list_devices(&self) -> Vec<TrustedDevice>;
}

/// Thread-safe in-memory trust store for tests and ephemeral hosts.
#[derive(Debug, Default)]
pub struct InMemoryTrustStore {
    devices: RwLock<HashMap<String, TrustedDevice>>,
}

impl InMemoryTrustStore {
    pub fn new() -> Self {
        Self::default()
    }
}

impl TrustedDeviceStore for InMemoryTrustStore {
    fn is_revoked(&self, device_id: &str) -> bool {
        self.devices
            .read()
            .ok()
            .and_then(|g| g.get(device_id).map(|d| d.revoked))
            .unwrap_or(false)
    }

    fn trust_device(&self, device: TrustedDevice) -> Result<(), NetworkError> {
        let mut guard = self
            .devices
            .write()
            .map_err(|_| NetworkError::Io(std::io::Error::other("trust store lock poisoned")))?;
        guard.insert(device.device_id.clone(), device);
        Ok(())
    }

    fn revoke_device(&self, device_id: &str) -> Result<(), NetworkError> {
        let mut guard = self
            .devices
            .write()
            .map_err(|_| NetworkError::Io(std::io::Error::other("trust store lock poisoned")))?;
        if let Some(entry) = guard.get_mut(device_id) {
            entry.revoked = true;
        } else {
            guard.insert(
                device_id.to_string(),
                TrustedDevice {
                    device_id: device_id.to_string(),
                    device_name: "Revoked Device".to_string(),
                    pubkey_fingerprint: String::new(),
                    paired_at_unix: 0,
                    revoked: true,
                },
            );
        }
        Ok(())
    }

    fn list_devices(&self) -> Vec<TrustedDevice> {
        self.devices
            .read()
            .map(|g| g.values().cloned().collect())
            .unwrap_or_default()
    }
}

/// Atomic JSON-backed trust store for persisting paired devices across restarts.
pub struct JsonFileTrustStore {
    path: PathBuf,
    inner: InMemoryTrustStore,
}

impl JsonFileTrustStore {
    /// Loads existing trusted devices from `path`, or starts empty if the file does not exist.
    pub fn load_or_create(path: impl AsRef<Path>) -> Result<Self, NetworkError> {
        let path = path.as_ref().to_path_buf();
        let inner = InMemoryTrustStore::new();
        if path.exists() {
            let bytes = std::fs::read(&path)?;
            if !bytes.is_empty() {
                let items: Vec<TrustedDevice> = serde_json::from_slice(&bytes)
                    .map_err(|e| NetworkError::Io(std::io::Error::other(e.to_string())))?;
                for item in items {
                    inner.trust_device(item)?;
                }
            }
        }
        Ok(Self { path, inner })
    }

    fn flush(&self) -> Result<(), NetworkError> {
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let items = self.inner.list_devices();
        let data = serde_json::to_vec_pretty(&items)
            .map_err(|e| NetworkError::Io(std::io::Error::other(e.to_string())))?;
        let tmp = self.path.with_extension("json.tmp");
        std::fs::write(&tmp, data)?;
        std::fs::rename(&tmp, &self.path)?;
        Ok(())
    }
}

impl TrustedDeviceStore for JsonFileTrustStore {
    fn is_revoked(&self, device_id: &str) -> bool {
        self.inner.is_revoked(device_id)
    }

    fn trust_device(&self, device: TrustedDevice) -> Result<(), NetworkError> {
        self.inner.trust_device(device)?;
        self.flush()
    }

    fn revoke_device(&self, device_id: &str) -> Result<(), NetworkError> {
        self.inner.revoke_device(device_id)?;
        self.flush()
    }

    fn list_devices(&self) -> Vec<TrustedDevice> {
        self.inner.list_devices()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_file_trust_store_persists_and_revokes() {
        let dir = std::env::temp_dir().join("slidedeck_trust_test");
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("trusted_devices.json");

        {
            let store = JsonFileTrustStore::load_or_create(&path).expect("create store");
            store
                .trust_device(TrustedDevice {
                    device_id: "iphone-15".to_string(),
                    device_name: "Presenter iPhone".to_string(),
                    pubkey_fingerprint: "0123456789abcdef".to_string(),
                    paired_at_unix: 1_700_000_000,
                    revoked: false,
                })
                .expect("trust");
            assert!(!store.is_revoked("iphone-15"));
            store.revoke_device("iphone-15").expect("revoke");
            assert!(store.is_revoked("iphone-15"));
        }

        let reloaded = JsonFileTrustStore::load_or_create(&path).expect("reload store");
        assert!(reloaded.is_revoked("iphone-15"));
        assert_eq!(reloaded.list_devices().len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
