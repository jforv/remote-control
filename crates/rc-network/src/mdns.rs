use crate::{DiscoveredHost, DiscoveryAdvertiser, DiscoveryBrowser, NetworkError};
use mdns_sd::{ServiceDaemon, ServiceEvent, ServiceInfo};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, RwLock};

/// `mDNS` / `DNS-SD` service type for `SlideDeck` Remote hosts.
pub const SERVICE_TYPE: &str = "_slidedeck._udp.local.";

/// Builds `TXT` properties for `mDNS` advertisement.
pub fn build_txt_properties(host: &DiscoveredHost) -> [(&'static str, String); 3] {
    [
        ("ver", rc_protocol::PROTOCOL_VERSION.to_string()),
        ("fp", host.pubkey_fingerprint.clone()),
        ("name", host.host_name.clone()),
    ]
}

/// Parses a resolved `mdns-sd` `ServiceInfo` into a `DiscoveredHost`.
pub fn parse_service_record(info: &ServiceInfo) -> Option<DiscoveredHost> {
    let addr = info
        .get_addresses_v4()
        .into_iter()
        .next()
        .map(|ip| (*ip).to_string())
        .or_else(|| info.get_addresses().iter().next().map(ToString::to_string))?;

    let host_name = info
        .get_property_val_str("name")
        .unwrap_or_else(|| info.get_hostname().trim_end_matches('.'))
        .to_string();

    let pubkey_fingerprint = info
        .get_property_val_str("fp")
        .unwrap_or_default()
        .to_string();

    Some(DiscoveredHost {
        host_name,
        addr,
        port: info.get_port(),
        pubkey_fingerprint,
    })
}

/// `mDNS` / `DNS-SD` advertiser for the Desktop Host.
pub struct MdnsAdvertiser {
    daemon: ServiceDaemon,
    active_fullname: Mutex<Option<String>>,
}

impl MdnsAdvertiser {
    pub fn new() -> Result<Self, NetworkError> {
        let daemon = ServiceDaemon::new()
            .map_err(|e| NetworkError::Io(std::io::Error::other(e.to_string())))?;
        Ok(Self {
            daemon,
            active_fullname: Mutex::new(None),
        })
    }
}

impl DiscoveryAdvertiser for MdnsAdvertiser {
    fn advertise(&self, host: &DiscoveredHost) -> Result<(), NetworkError> {
        let props = build_txt_properties(host);
        let prop_refs: [(&str, &str); 3] = [
            (props[0].0, props[0].1.as_str()),
            (props[1].0, props[1].1.as_str()),
            (props[2].0, props[2].1.as_str()),
        ];
        let hostname_local = format!("{}.local.", host.host_name.replace(' ', "-"));
        let info = ServiceInfo::new(
            SERVICE_TYPE,
            &host.host_name,
            &hostname_local,
            host.addr.as_str(),
            host.port,
            &prop_refs[..],
        )
        .map_err(|e| NetworkError::Io(std::io::Error::other(e.to_string())))?;

        let fullname = info.get_fullname().to_string();
        self.daemon
            .register(info)
            .map_err(|e| NetworkError::Io(std::io::Error::other(e.to_string())))?;

        if let Ok(mut guard) = self.active_fullname.lock() {
            *guard = Some(fullname);
        }
        Ok(())
    }

    fn stop(&self) -> Result<(), NetworkError> {
        if let Ok(mut guard) = self.active_fullname.lock() {
            if let Some(fullname) = guard.take() {
                let _ = self.daemon.unregister(&fullname);
            }
        }
        Ok(())
    }
}

/// `mDNS` / `DNS-SD` browser for the Mobile Controller.
pub struct MdnsBrowser {
    hosts: Arc<RwLock<HashMap<String, DiscoveredHost>>>,
    _daemon: ServiceDaemon,
}

impl MdnsBrowser {
    pub fn start() -> Result<Self, NetworkError> {
        let daemon = ServiceDaemon::new()
            .map_err(|e| NetworkError::Io(std::io::Error::other(e.to_string())))?;
        let receiver = daemon
            .browse(SERVICE_TYPE)
            .map_err(|e| NetworkError::Io(std::io::Error::other(e.to_string())))?;
        let hosts: Arc<RwLock<HashMap<String, DiscoveredHost>>> =
            Arc::new(RwLock::new(HashMap::new()));
        let hosts_bg = Arc::clone(&hosts);

        std::thread::spawn(move || {
            while let Ok(event) = receiver.recv() {
                match event {
                    ServiceEvent::ServiceResolved(info) => {
                        if let Some(host) = parse_service_record(&info) {
                            if let Ok(mut g) = hosts_bg.write() {
                                g.insert(info.get_fullname().to_string(), host);
                            }
                        }
                    }
                    ServiceEvent::ServiceRemoved(_, fullname) => {
                        if let Ok(mut g) = hosts_bg.write() {
                            g.remove(&fullname);
                        }
                    }
                    _ => {}
                }
            }
        });

        Ok(Self {
            hosts,
            _daemon: daemon,
        })
    }
}

impl DiscoveryBrowser for MdnsBrowser {
    fn snapshot(&self) -> Vec<DiscoveredHost> {
        self.hosts
            .read()
            .map(|g| g.values().cloned().collect())
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_txt_and_parses_service_info() {
        let host = DiscoveredHost {
            host_name: "Stage-MacBook".to_string(),
            addr: "192.168.1.50".to_string(),
            port: 47890,
            pubkey_fingerprint: "0123456789abcdef".to_string(),
        };
        let props = build_txt_properties(&host);
        assert_eq!(props[0], ("ver", "1".to_string()));
        assert_eq!(props[1], ("fp", "0123456789abcdef".to_string()));
        assert_eq!(props[2], ("name", "Stage-MacBook".to_string()));

        let prop_refs = [
            (props[0].0, props[0].1.as_str()),
            (props[1].0, props[1].1.as_str()),
            (props[2].0, props[2].1.as_str()),
        ];
        let info = ServiceInfo::new(
            SERVICE_TYPE,
            "Stage-MacBook",
            "Stage-MacBook.local.",
            "192.168.1.50",
            47890,
            &prop_refs[..],
        )
        .expect("valid ServiceInfo");

        let parsed = parse_service_record(&info).expect("parsed host");
        assert_eq!(parsed, host);
    }
}
