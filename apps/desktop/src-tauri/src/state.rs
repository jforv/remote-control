use rc_crypto::PairingSession;
use rc_network::{InMemoryTrustStore, SessionStateMachine};
use rc_overlay::OverlayScene;
use rc_presentation::{AdapterRegistry, MockPresentationAdapter, OverlayPort, UniversalHidAdapter};
use rc_protocol::{OverlayMode, SlideState};
use std::sync::{Arc, Mutex};

/// Bridges `OverlayPort` trait calls into the shared `OverlayScene`.
pub struct SharedOverlayPort {
    scene: Arc<Mutex<OverlayScene>>,
}

impl SharedOverlayPort {
    pub fn new(scene: Arc<Mutex<OverlayScene>>) -> Self {
        Self { scene }
    }
}

impl OverlayPort for SharedOverlayPort {
    fn set_mode(&self, mode: OverlayMode) {
        if let Ok(mut guard) = self.scene.lock() {
            guard.set_mode(mode);
        }
    }

    fn undo_annotation(&self) {
        if let Ok(mut guard) = self.scene.lock() {
            guard.undo_stroke();
        }
    }

    fn clear_annotations(&self) {
        if let Ok(mut guard) = self.scene.lock() {
            guard.clear_strokes();
        }
    }
}

pub struct HostRuntimeState {
    pub registry: AdapterRegistry,
    pub session: SessionStateMachine,
    pub overlay_scene: Arc<Mutex<OverlayScene>>,
    pub overlay_port: SharedOverlayPort,
    pub active_pairing: Option<PairingSession>,
    pub trust_store: InMemoryTrustStore,
    pub audit_trail: Vec<String>,
}

impl Default for HostRuntimeState {
    fn default() -> Self {
        let mut registry = AdapterRegistry::new();
        registry.register(Box::new(UniversalHidAdapter::default()));
        registry.register(Box::new(MockPresentationAdapter::new(
            "powerpoint-mock",
            "PowerPoint (Simulated)",
            100,
            true,
        )));
        let overlay_scene = Arc::new(Mutex::new(OverlayScene::new()));
        let overlay_port = SharedOverlayPort::new(Arc::clone(&overlay_scene));

        Self {
            registry,
            session: SessionStateMachine::new(0),
            overlay_scene,
            overlay_port,
            active_pairing: None,
            trust_store: InMemoryTrustStore::new(),
            audit_trail: Vec::new(),
        }
    }
}

impl HostRuntimeState {
    pub fn snapshot_slide_state(&self) -> SlideState {
        if let Some(adapter) = self.registry.active() {
            if let Some(inspector) = adapter.inspector() {
                if let Ok(mut state) = inspector.current_state() {
                    if let Ok(scene) = self.overlay_scene.lock() {
                        state.overlay_mode = scene.mode();
                    }
                    return state;
                }
            }
        }
        SlideState {
            app_name: "Universal Mode".to_string(),
            current_slide: 1,
            total_slides: 1,
            is_presenting: false,
            blank_mode: None,
            overlay_mode: OverlayMode::Hidden,
        }
    }
}
