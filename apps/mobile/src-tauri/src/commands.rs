#![allow(clippy::needless_pass_by_value)]

use crate::state::MobileControllerState;
use rc_algorithms::{GestureTrigger, MappedAction, RadialTool, VolumeButtonEvent};
use rc_crypto::parse_pairing_uri;
use rc_network::DiscoveryBrowser;
use rc_protocol::{ControlCommand, InteractionMode, OverlayMode};
use serde::Serialize;
use std::sync::Mutex;
use tauri::State;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum MobileAppError {
    #[error("state lock poisoned")]
    LockPoisoned,
    #[error("unknown gesture trigger: {0}")]
    UnknownGesture(String),
    #[error("invalid pairing URI: {0}")]
    InvalidPairing(#[from] rc_crypto::CryptoError),
}

impl Serialize for MobileAppError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::ser::Serializer,
    {
        serializer.serialize_str(&self.to_string())
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ControllerStatusDto {
    pub interaction_mode: InteractionMode,
    pub volume_nav_enabled: bool,
    pub active_tool: Option<RadialTool>,
    pub overlay_mode: OverlayMode,
    pub last_action_label: String,
}

fn snapshot(guard: &MobileControllerState) -> ControllerStatusDto {
    ControllerStatusDto {
        interaction_mode: guard.mapper.mode(),
        volume_nav_enabled: guard.volume_nav_enabled,
        active_tool: guard.active_tool,
        overlay_mode: guard.overlay_mode,
        last_action_label: guard.last_action_label.clone(),
    }
}

fn apply_mapped_action(guard: &mut MobileControllerState, mapped: &MappedAction) {
    match mapped {
        MappedAction::None => {}
        MappedAction::SendCommand(cmd) => {
            if let ControlCommand::SetOverlayMode(mode) = cmd {
                guard.overlay_mode = *mode;
            }
            guard.last_action_label = format!("Command: {cmd:?}");
        }
        MappedAction::PointerMove { x, y } => {
            guard.overlay_mode = OverlayMode::Laser;
            guard.last_action_label = format!("Laser ({x:.2}, {y:.2})");
        }
        MappedAction::PointerRelease => {
            guard.last_action_label = "Laser released".to_string();
        }
        MappedAction::AdjustSpotlightRadius { delta } => {
            guard.last_action_label = format!("Spotlight delta {delta:+.2}");
        }
        MappedAction::ToggleVolumeMode => {
            guard.volume_nav_enabled = !guard.volume_nav_enabled;
            guard.last_action_label = if guard.volume_nav_enabled {
                "Volume Nav Enabled".to_string()
            } else {
                "Volume Nav Paused".to_string()
            };
        }
        MappedAction::ToggleAirMouse => {
            guard.last_action_label = "Air-Mouse Toggled".to_string();
        }
    }
}

#[tauri::command]
pub fn get_controller_status(
    state: State<'_, Mutex<MobileControllerState>>,
) -> Result<ControllerStatusDto, MobileAppError> {
    let guard = state.lock().map_err(|_| MobileAppError::LockPoisoned)?;
    Ok(snapshot(&guard))
}

#[tauri::command]
pub fn set_interaction_mode(
    mode: InteractionMode,
    state: State<'_, Mutex<MobileControllerState>>,
) -> Result<ControllerStatusDto, MobileAppError> {
    let mut guard = state.lock().map_err(|_| MobileAppError::LockPoisoned)?;
    guard.mapper.set_mode(mode);
    guard.last_action_label = format!("Mode: {mode:?}");
    Ok(snapshot(&guard))
}

#[tauri::command]
pub fn set_volume_nav_enabled(
    enabled: bool,
    state: State<'_, Mutex<MobileControllerState>>,
) -> Result<ControllerStatusDto, MobileAppError> {
    let mut guard = state.lock().map_err(|_| MobileAppError::LockPoisoned)?;
    guard.volume_nav_enabled = enabled;
    guard.last_action_label = if enabled {
        "Volume Nav Enabled".to_string()
    } else {
        "Volume Nav Paused".to_string()
    };
    Ok(snapshot(&guard))
}

#[tauri::command]
pub fn select_radial_tool(
    tool: RadialTool,
    state: State<'_, Mutex<MobileControllerState>>,
) -> Result<ControllerStatusDto, MobileAppError> {
    let mut guard = state.lock().map_err(|_| MobileAppError::LockPoisoned)?;
    guard.active_tool = Some(tool);
    let mapped = guard.mapper.map_radial_tool(tool);
    apply_mapped_action(&mut guard, &mapped);
    Ok(snapshot(&guard))
}

#[tauri::command]
pub fn classify_radial_fab(
    dx: f32,
    dy: f32,
    state: State<'_, Mutex<MobileControllerState>>,
) -> Result<Option<RadialTool>, MobileAppError> {
    let mut guard = state.lock().map_err(|_| MobileAppError::LockPoisoned)?;
    Ok(guard.radial_classifier.classify(dx, dy))
}

#[tauri::command]
pub fn dispatch_gesture_trigger(
    trigger: String,
    state: State<'_, Mutex<MobileControllerState>>,
) -> Result<ControllerStatusDto, MobileAppError> {
    let parsed = match trigger.as_str() {
        "SwipeLeft" => GestureTrigger::SwipeLeft,
        "SwipeRight" => GestureTrigger::SwipeRight,
        "TwoFingerTap" => GestureTrigger::TwoFingerTap,
        "TwoFingerSwipeLeft" => GestureTrigger::TwoFingerSwipeLeft,
        "TwoFingerSwipeDown" => GestureTrigger::TwoFingerSwipeDown,
        "ThreeFingerSwipeUp" => GestureTrigger::ThreeFingerSwipeUp,
        "ThreeFingerSwipeDown" => GestureTrigger::ThreeFingerSwipeDown,
        _ => return Err(MobileAppError::UnknownGesture(trigger)),
    };

    let mut guard = state.lock().map_err(|_| MobileAppError::LockPoisoned)?;
    let mapped = guard.mapper.map_gesture(parsed);
    apply_mapped_action(&mut guard, &mapped);
    Ok(snapshot(&guard))
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscoveredHostDto {
    pub host_name: String,
    pub addr: String,
    pub port: u16,
    pub pubkey_fingerprint: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ParsedPairingUriDto {
    pub addr: String,
    pub port: u16,
    pub pubkey_fingerprint: String,
    pub pin_code: String,
    pub expires_at_unix: u64,
}

#[tauri::command]
pub fn parse_qr_pairing_uri(uri: String) -> Result<ParsedPairingUriDto, MobileAppError> {
    let parsed = parse_pairing_uri(&uri)?;
    Ok(ParsedPairingUriDto {
        addr: parsed.addr,
        port: parsed.port,
        pubkey_fingerprint: parsed.pubkey_fingerprint,
        pin_code: parsed.pin_code,
        expires_at_unix: parsed.expires_at_unix,
    })
}

#[tauri::command]
pub fn get_discovered_hosts(
    state: State<'_, Mutex<MobileControllerState>>,
) -> Result<Vec<DiscoveredHostDto>, MobileAppError> {
    let guard = state.lock().map_err(|_| MobileAppError::LockPoisoned)?;
    let hosts = guard
        .mdns_browser
        .as_ref()
        .map(|b| {
            b.snapshot()
                .into_iter()
                .map(|h| DiscoveredHostDto {
                    host_name: h.host_name,
                    addr: h.addr,
                    port: h.port,
                    pubkey_fingerprint: h.pubkey_fingerprint,
                })
                .collect()
        })
        .unwrap_or_default();
    Ok(hosts)
}

#[tauri::command]
pub fn dispatch_volume_event(
    event: VolumeButtonEvent,
    state: State<'_, Mutex<MobileControllerState>>,
) -> Result<ControllerStatusDto, MobileAppError> {
    let mut guard = state.lock().map_err(|_| MobileAppError::LockPoisoned)?;
    if guard.volume_nav_enabled {
        let action = guard.volume_fsm.process(event);
        let mapped = guard.mapper.map_volume(action);
        apply_mapped_action(&mut guard, &mapped);
    }
    Ok(snapshot(&guard))
}
