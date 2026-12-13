use rc_algorithms::{
    ControllerPreferences, GestureCommandMapper, GestureRecognizerFsm, RadialMenuClassifier,
    RadialTool, VolumeButtonFsm,
};
use rc_network::MdnsBrowser;
use rc_protocol::{ControlCommand, InteractionMode, OverlayMode, PointerDatagram};
use std::path::PathBuf;
use std::time::Instant;

pub enum MobileOutbound {
    Command(ControlCommand),
    Pointer(PointerDatagram),
}

pub struct MobileControllerState {
    pub mapper: GestureCommandMapper,
    pub gesture_fsm: GestureRecognizerFsm,
    pub radial_classifier: RadialMenuClassifier,
    pub volume_fsm: VolumeButtonFsm,
    pub volume_nav_enabled: bool,
    pub active_tool: Option<RadialTool>,
    pub overlay_mode: OverlayMode,
    pub last_action_label: String,
    pub mdns_browser: Option<MdnsBrowser>,
    pub preferences_path: Option<PathBuf>,
    pub pointer_seq: u64,
    pub pointer_origin: Instant,
    pub connected_host: Option<String>,
    pub outbound_tx: Option<tokio::sync::mpsc::Sender<MobileOutbound>>,
}

impl Default for MobileControllerState {
    fn default() -> Self {
        let mut mapper = GestureCommandMapper::new(InteractionMode::Hybrid);
        let mut volume_nav_enabled = true;
        let preferences_path = std::env::temp_dir()
            .join("slidedeck-mobile")
            .join("preferences.json");

        if let Ok(bytes) = std::fs::read(&preferences_path) {
            if let Ok(prefs) = serde_json::from_slice::<ControllerPreferences>(&bytes) {
                mapper.apply_preferences(&prefs);
                volume_nav_enabled = prefs.volume_nav_enabled;
            }
        }

        Self {
            mapper,
            gesture_fsm: GestureRecognizerFsm::default(),
            radial_classifier: RadialMenuClassifier::default(),
            volume_fsm: VolumeButtonFsm::default(),
            volume_nav_enabled,
            active_tool: Some(RadialTool::Laser),
            overlay_mode: OverlayMode::Hidden,
            last_action_label: "Ready for Stage Mode".to_string(),
            mdns_browser: MdnsBrowser::start().ok(),
            preferences_path: Some(preferences_path),
            pointer_seq: 1,
            pointer_origin: Instant::now(),
            connected_host: None,
            outbound_tx: None,
        }
    }
}

impl MobileControllerState {
    pub fn persist_preferences(&self) {
        let Some(path) = &self.preferences_path else {
            return;
        };
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let prefs = self.mapper.export_preferences(self.volume_nav_enabled);
        if let Ok(data) = serde_json::to_vec_pretty(&prefs) {
            let tmp = path.with_extension("json.tmp");
            if std::fs::write(&tmp, data).is_ok() {
                let _ = std::fs::rename(&tmp, path);
            }
        }
    }
}
