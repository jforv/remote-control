use rc_algorithms::{
    AirMouseController, ControllerPreferences, GestureCommandMapper, GestureRecognizerFsm,
    RadialMenuClassifier, RadialTool, VolumeButtonFsm,
};
use rc_network::MdnsBrowser;
use rc_protocol::{ControlCommand, InteractionMode, OverlayMode, PointerDatagram, SlideState};
use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::time::Instant;

const MAX_CACHED_PREVIEWS: usize = 32;

/// Pure-Rust base64 data-URL encoder for `image/png` slide previews.
pub fn encode_png_data_url(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut encoded =
        String::with_capacity("data:image/png;base64,".len() + bytes.len().div_ceil(3) * 4);
    encoded.push_str("data:image/png;base64,");
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0];
        let b1 = chunk.get(1).copied().unwrap_or(0);
        let b2 = chunk.get(2).copied().unwrap_or(0);
        let n = (u32::from(b0) << 16) | (u32::from(b1) << 8) | u32::from(b2);
        encoded.push(TABLE[((n >> 18) & 0x3F) as usize] as char);
        encoded.push(TABLE[((n >> 12) & 0x3F) as usize] as char);
        encoded.push(if chunk.len() > 1 {
            TABLE[((n >> 6) & 0x3F) as usize] as char
        } else {
            '='
        });
        encoded.push(if chunk.len() > 2 {
            TABLE[(n & 0x3F) as usize] as char
        } else {
            '='
        });
    }
    encoded
}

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
    pub slide_state: SlideState,
    pub speaker_notes: String,
    pub slide_previews: HashMap<u16, String>,
    pub preview_order: VecDeque<u16>,
    pub timer_started_at: Option<Instant>,
    pub timer_accumulated_secs: u64,
    pub timer_target_secs: u64,
    pub air_mouse: AirMouseController,
    pub floating_bubble_active: bool,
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
            slide_state: SlideState {
                app_name: "Waiting for Host".to_string(),
                current_slide: 1,
                total_slides: 1,
                is_presenting: false,
                blank_mode: None,
                overlay_mode: OverlayMode::Hidden,
            },
            speaker_notes: "Swipe left/right for slides, long-press + drag for instant laser, or use the Floating Multi-Tool FAB & hardware volume buttons.".to_string(),
            slide_previews: HashMap::new(),
            preview_order: VecDeque::new(),
            timer_started_at: None,
            timer_accumulated_secs: 0,
            timer_target_secs: 900,
            air_mouse: AirMouseController::new(),
            floating_bubble_active: false,
        }
    }
}

impl MobileControllerState {
    pub fn cache_preview(&mut self, slide_index: u16, png_bytes: &[u8]) {
        if !self.slide_previews.contains_key(&slide_index)
            && self.slide_previews.len() >= MAX_CACHED_PREVIEWS
        {
            if let Some(evicted) = self.preview_order.pop_front() {
                self.slide_previews.remove(&evicted);
            }
        }
        self.slide_previews
            .insert(slide_index, encode_png_data_url(png_bytes));
        self.preview_order.retain(|&idx| idx != slide_index);
        self.preview_order.push_back(slide_index);
    }

    pub fn current_preview_data_url(&self) -> Option<String> {
        self.slide_previews
            .get(&self.slide_state.current_slide)
            .cloned()
    }

    pub fn timer_elapsed_secs(&self) -> u64 {
        let running_secs = self
            .timer_started_at
            .map_or(0, |started| started.elapsed().as_secs());
        self.timer_accumulated_secs.saturating_add(running_secs)
    }

    pub fn start_timer(&mut self) {
        if self.timer_started_at.is_none() {
            self.timer_started_at = Some(Instant::now());
        }
    }

    pub fn pause_timer(&mut self) {
        if let Some(started) = self.timer_started_at.take() {
            self.timer_accumulated_secs = self
                .timer_accumulated_secs
                .saturating_add(started.elapsed().as_secs());
        }
    }

    pub fn reset_timer(&mut self) {
        self.timer_started_at = None;
        self.timer_accumulated_secs = 0;
    }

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
