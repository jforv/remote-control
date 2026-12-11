use rc_algorithms::{
    GestureCommandMapper, GestureRecognizerFsm, RadialMenuClassifier, RadialTool, VolumeButtonFsm,
};
use rc_network::MdnsBrowser;
use rc_protocol::{InteractionMode, OverlayMode};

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
}

impl Default for MobileControllerState {
    fn default() -> Self {
        Self {
            mapper: GestureCommandMapper::new(InteractionMode::Hybrid),
            gesture_fsm: GestureRecognizerFsm::default(),
            radial_classifier: RadialMenuClassifier::default(),
            volume_fsm: VolumeButtonFsm::default(),
            volume_nav_enabled: true,
            active_tool: Some(RadialTool::Laser),
            overlay_mode: OverlayMode::Hidden,
            last_action_label: "Ready for Stage Mode".to_string(),
            mdns_browser: MdnsBrowser::start().ok(),
        }
    }
}
