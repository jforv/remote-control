#![allow(clippy::needless_pass_by_value)]
#![allow(clippy::used_underscore_binding)]

use crate::state::{MobileControllerState, MobileOutbound};
use rc_algorithms::{GestureKind, GestureTrigger, MappedAction, RadialTool, VolumeButtonEvent};
use rc_crypto::parse_pairing_uri;
use rc_network::{DiscoveryBrowser, LanMobileSession};
use rc_protocol::{
    BlankMode, ControlCommand, HostEvent, InteractionMode, OverlayMode, PointerDatagram,
    PointerMode,
};
use serde::Serialize;
use std::net::SocketAddr;
use std::sync::Mutex;
use tauri::{Emitter, Manager, State};
use tauri_plugin_volume_keys::{FloatingBubbleState, HapticPattern, VolumeKeysExt};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum MobileAppError {
    #[error("state lock poisoned")]
    LockPoisoned,
    #[error("unknown gesture trigger: {0}")]
    UnknownGesture(String),
    #[error("unknown command: {0}")]
    UnknownCommand(String),
    #[error("invalid pairing URI: {0}")]
    InvalidPairing(#[from] rc_crypto::CryptoError),
    #[error("network error: {0}")]
    Network(#[from] rc_network::NetworkError),
    #[error("invalid host address: {0}")]
    InvalidAddress(String),
}

impl Serialize for MobileAppError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::ser::Serializer,
    {
        serializer.serialize_str(&self.to_string())
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GestureBindingDto {
    pub gesture: GestureKind,
    pub command: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SlideStateDto {
    pub app_name: String,
    pub current_slide: u16,
    pub total_slides: u16,
    pub is_presenting: bool,
    pub blank_mode: Option<BlankMode>,
    pub overlay_mode: OverlayMode,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PresentationTimerDto {
    pub running: bool,
    pub elapsed_secs: u64,
    pub target_secs: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ControllerStatusDto {
    pub interaction_mode: InteractionMode,
    pub volume_nav_enabled: bool,
    pub active_tool: Option<RadialTool>,
    pub overlay_mode: OverlayMode,
    pub last_action_label: String,
    pub gesture_bindings: Vec<GestureBindingDto>,
    pub connected_host: Option<String>,
    pub slide_state: SlideStateDto,
    pub speaker_notes: String,
    pub current_preview_data_url: Option<String>,
    pub timer: PresentationTimerDto,
    pub air_mouse_enabled: bool,
    pub floating_bubble_active: bool,
}

fn command_name(cmd: &ControlCommand) -> String {
    match cmd {
        ControlCommand::NextSlide => "NextSlide",
        ControlCommand::PrevSlide => "PrevSlide",
        ControlCommand::FirstSlide => "FirstSlide",
        ControlCommand::LastSlide => "LastSlide",
        ControlCommand::StartPresentation => "StartPresentation",
        ControlCommand::EndPresentation => "EndPresentation",
        ControlCommand::ToggleBlank(_) => "ToggleBlank",
        ControlCommand::UndoAnnotation => "UndoAnnotation",
        ControlCommand::ClearAnnotations => "ClearAnnotations",
        ControlCommand::GoToSlide(_) => "GoToSlide",
        ControlCommand::SetOverlayMode(_) => "SetOverlayMode",
        ControlCommand::Ping(_) => "Ping",
    }
    .to_string()
}

fn snapshot(guard: &MobileControllerState) -> ControllerStatusDto {
    let gesture_bindings = guard
        .mapper
        .all_bindings()
        .into_iter()
        .map(|(gesture, cmd)| GestureBindingDto {
            gesture,
            command: command_name(&cmd),
        })
        .collect();

    ControllerStatusDto {
        interaction_mode: guard.mapper.mode(),
        volume_nav_enabled: guard.volume_nav_enabled,
        active_tool: guard.active_tool,
        overlay_mode: guard.overlay_mode,
        last_action_label: guard.last_action_label.clone(),
        gesture_bindings,
        connected_host: guard.connected_host.clone(),
        slide_state: SlideStateDto {
            app_name: guard.slide_state.app_name.clone(),
            current_slide: guard.slide_state.current_slide,
            total_slides: guard.slide_state.total_slides,
            is_presenting: guard.slide_state.is_presenting,
            blank_mode: guard.slide_state.blank_mode,
            overlay_mode: guard.slide_state.overlay_mode,
        },
        speaker_notes: guard.speaker_notes.clone(),
        current_preview_data_url: guard.current_preview_data_url(),
        timer: PresentationTimerDto {
            running: guard.timer_started_at.is_some(),
            elapsed_secs: guard.timer_elapsed_secs(),
            target_secs: guard.timer_target_secs,
        },
        air_mouse_enabled: guard.air_mouse.is_enabled(),
        floating_bubble_active: guard.floating_bubble_active,
    }
}

fn apply_mapped_action(guard: &mut MobileControllerState, mapped: &MappedAction) {
    match mapped {
        MappedAction::None => {}
        MappedAction::SendCommand(cmd) => {
            if let ControlCommand::SetOverlayMode(mode) = cmd {
                guard.overlay_mode = *mode;
            }
            if let Some(tx) = &guard.outbound_tx {
                let _ = tx.try_send(MobileOutbound::Command(cmd.clone()));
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
            let next = !guard.air_mouse.is_enabled();
            guard.air_mouse.set_enabled(next);
            guard.last_action_label = if next {
                "Air-Mouse Enabled".to_string()
            } else {
                "Air-Mouse Paused".to_string()
            };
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
    guard.persist_preferences();
    Ok(snapshot(&guard))
}

#[tauri::command]
pub fn set_volume_nav_enabled(
    enabled: bool,
    app: tauri::AppHandle,
    state: State<'_, Mutex<MobileControllerState>>,
) -> Result<ControllerStatusDto, MobileAppError> {
    let mut guard = state.lock().map_err(|_| MobileAppError::LockPoisoned)?;
    guard.volume_nav_enabled = enabled;
    guard.last_action_label = if enabled {
        "Volume Nav Enabled".to_string()
    } else {
        "Volume Nav Paused".to_string()
    };
    guard.persist_preferences();
    let _ = app.volume_keys().set_intercept_enabled(enabled);
    Ok(snapshot(&guard))
}

#[tauri::command]
pub fn set_gesture_binding(
    gesture: GestureKind,
    command: String,
    state: State<'_, Mutex<MobileControllerState>>,
) -> Result<ControllerStatusDto, MobileAppError> {
    let parsed = match command.as_str() {
        "NextSlide" => ControlCommand::NextSlide,
        "PrevSlide" => ControlCommand::PrevSlide,
        "FirstSlide" => ControlCommand::FirstSlide,
        "LastSlide" => ControlCommand::LastSlide,
        "StartPresentation" => ControlCommand::StartPresentation,
        "EndPresentation" => ControlCommand::EndPresentation,
        "ToggleBlank" => ControlCommand::ToggleBlank(BlankMode::Black),
        "UndoAnnotation" => ControlCommand::UndoAnnotation,
        "ClearAnnotations" => ControlCommand::ClearAnnotations,
        _ => return Err(MobileAppError::UnknownCommand(command)),
    };

    let mut guard = state.lock().map_err(|_| MobileAppError::LockPoisoned)?;
    guard.mapper.set_gesture_binding(gesture, parsed);
    guard.last_action_label = format!("Bound {gesture:?} -> {command}");
    guard.persist_preferences();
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
    let hosts = guard.mdns_browser.as_ref().map_or_else(Vec::new, |b| {
        b.snapshot()
            .into_iter()
            .map(|h| DiscoveredHostDto {
                host_name: h.host_name,
                addr: h.addr,
                port: h.port,
                pubkey_fingerprint: h.pubkey_fingerprint,
            })
            .collect()
    });
    Ok(hosts)
}

#[tauri::command]
pub fn dispatch_volume_event(
    event: VolumeButtonEvent,
    app: tauri::AppHandle,
    state: State<'_, Mutex<MobileControllerState>>,
) -> Result<ControllerStatusDto, MobileAppError> {
    let mut guard = state.lock().map_err(|_| MobileAppError::LockPoisoned)?;
    if guard.volume_nav_enabled {
        let action = guard.volume_fsm.process(event);
        let mapped = guard.mapper.map_volume(action);
        apply_mapped_action(&mut guard, &mapped);

        let haptic = match action {
            rc_algorithms::VolumeAction::NextSlide => Some(HapticPattern::NextSlideTick),
            rc_algorithms::VolumeAction::PrevSlide => Some(HapticPattern::PrevSlideDoubleTick),
            rc_algorithms::VolumeAction::ToggleBlank => Some(HapticPattern::BlankHeavyPulse),
            rc_algorithms::VolumeAction::None => None,
        };
        if let Some(pattern) = haptic {
            let _ = app.volume_keys().trigger_haptic(pattern);
        }
    }
    Ok(snapshot(&guard))
}

#[tauri::command]
pub fn send_pointer_sample(
    x_norm: f32,
    y_norm: f32,
    mode: PointerMode,
    pressure: Option<u8>,
    state: State<'_, Mutex<MobileControllerState>>,
) -> Result<(), MobileAppError> {
    let mut guard = state.lock().map_err(|_| MobileAppError::LockPoisoned)?;
    let seq = guard.pointer_seq;
    guard.pointer_seq += 1;
    let timestamp_us = guard.pointer_origin.elapsed().as_micros() as u32;
    guard.overlay_mode = match mode {
        PointerMode::Laser => OverlayMode::Laser,
        PointerMode::Spotlight => OverlayMode::Spotlight,
        PointerMode::InkDown | PointerMode::InkMove | PointerMode::InkUp => OverlayMode::Ink,
        PointerMode::Hover => guard.overlay_mode,
    };

    let dg = PointerDatagram {
        seq,
        timestamp_us,
        x_norm: x_norm.clamp(0.0, 1.0),
        y_norm: y_norm.clamp(0.0, 1.0),
        mode,
        pressure: pressure.unwrap_or(255),
    };
    if let Some(tx) = &guard.outbound_tx {
        let _ = tx.try_send(MobileOutbound::Pointer(dg));
    }
    Ok(())
}

#[tauri::command]
pub async fn connect_host(
    addr: String,
    port: u16,
    pin_code: String,
    device_name: Option<String>,
    app: tauri::AppHandle,
    state: State<'_, Mutex<MobileControllerState>>,
) -> Result<ControllerStatusDto, MobileAppError> {
    let target = format!("{addr}:{port}");
    let socket_addr: SocketAddr = target
        .parse()
        .map_err(|_| MobileAppError::InvalidAddress(target.clone()))?;
    let name = device_name.unwrap_or_else(|| "SlideDeck Mobile".to_string());
    let session =
        LanMobileSession::connect_and_pair(socket_addr, pin_code, "mobile-stage", name).await?;

    let (mut ctrl_tx, mut ctrl_rx, mut ptr_tx) = session.into_split();
    let (tx, mut rx) = tokio::sync::mpsc::channel::<MobileOutbound>(64);
    tauri::async_runtime::spawn(async move {
        while let Some(item) = rx.recv().await {
            let res = match item {
                MobileOutbound::Command(cmd) => ctrl_tx.send_command(cmd).await,
                MobileOutbound::Pointer(dg) => ptr_tx.send_pointer_datagram(dg).await,
            };
            if res.is_err() {
                break;
            }
        }
    });

    let app_handle = app.clone();
    tauri::async_runtime::spawn(async move {
        while let Ok(event) = ctrl_rx.recv_event().await {
            let status_opt = {
                let state_ref = app_handle.state::<Mutex<MobileControllerState>>();
                let Ok(mut guard) = state_ref.lock() else {
                    break;
                };
                match event {
                    HostEvent::SlideStateChanged(slide) => {
                        guard.overlay_mode = slide.overlay_mode;
                        guard.slide_state = slide;
                    }
                    HostEvent::SpeakerNotesUpdated { notes, .. } => {
                        guard.speaker_notes = notes;
                    }
                    HostEvent::SlidePreviewUpdated {
                        slide_index,
                        png_bytes,
                        ..
                    } => {
                        guard.cache_preview(slide_index, &png_bytes);
                    }
                    HostEvent::SessionRevoked => {
                        guard.connected_host = None;
                        guard.outbound_tx = None;
                        guard.last_action_label = "Session revoked by Host".to_string();
                    }
                    HostEvent::Pong(_) => {}
                }
                Some(snapshot(&guard))
            };
            if let Some(status) = status_opt {
                let _ = app_handle.emit("controller-status", status);
            }
        }
    });

    let mut guard = state.lock().map_err(|_| MobileAppError::LockPoisoned)?;
    guard.outbound_tx = Some(tx);
    guard.connected_host = Some(target.clone());
    guard.last_action_label = format!("Connected to {target}");
    Ok(snapshot(&guard))
}

#[tauri::command]
pub fn start_timer(
    state: State<'_, Mutex<MobileControllerState>>,
) -> Result<ControllerStatusDto, MobileAppError> {
    let mut guard = state.lock().map_err(|_| MobileAppError::LockPoisoned)?;
    guard.start_timer();
    Ok(snapshot(&guard))
}

#[tauri::command]
pub fn pause_timer(
    state: State<'_, Mutex<MobileControllerState>>,
) -> Result<ControllerStatusDto, MobileAppError> {
    let mut guard = state.lock().map_err(|_| MobileAppError::LockPoisoned)?;
    guard.pause_timer();
    Ok(snapshot(&guard))
}

#[tauri::command]
pub fn reset_timer(
    state: State<'_, Mutex<MobileControllerState>>,
) -> Result<ControllerStatusDto, MobileAppError> {
    let mut guard = state.lock().map_err(|_| MobileAppError::LockPoisoned)?;
    guard.reset_timer();
    Ok(snapshot(&guard))
}

#[tauri::command]
pub fn set_timer_target(
    target_secs: u64,
    state: State<'_, Mutex<MobileControllerState>>,
) -> Result<ControllerStatusDto, MobileAppError> {
    let mut guard = state.lock().map_err(|_| MobileAppError::LockPoisoned)?;
    guard.timer_target_secs = target_secs.max(60);
    Ok(snapshot(&guard))
}

#[tauri::command]
pub fn set_air_mouse_enabled(
    enabled: bool,
    state: State<'_, Mutex<MobileControllerState>>,
) -> Result<ControllerStatusDto, MobileAppError> {
    let mut guard = state.lock().map_err(|_| MobileAppError::LockPoisoned)?;
    guard.air_mouse.set_enabled(enabled);
    guard.last_action_label = if enabled {
        "Air-Mouse Enabled".to_string()
    } else {
        "Air-Mouse Paused".to_string()
    };
    if !enabled {
        let seq = guard.pointer_seq;
        guard.pointer_seq += 1;
        let timestamp_us = guard.pointer_origin.elapsed().as_micros() as u32;
        if let Some(tx) = &guard.outbound_tx {
            let _ = tx.try_send(MobileOutbound::Pointer(PointerDatagram {
                seq,
                timestamp_us,
                x_norm: 0.5,
                y_norm: 0.5,
                mode: PointerMode::Hover,
                pressure: 0,
            }));
        }
    }
    Ok(snapshot(&guard))
}

#[tauri::command]
pub fn recenter_air_mouse(
    state: State<'_, Mutex<MobileControllerState>>,
) -> Result<ControllerStatusDto, MobileAppError> {
    let mut guard = state.lock().map_err(|_| MobileAppError::LockPoisoned)?;
    guard.air_mouse.recenter();
    guard.last_action_label = "Air-Mouse Recentered".to_string();
    let seq = guard.pointer_seq;
    guard.pointer_seq += 1;
    let timestamp_us = guard.pointer_origin.elapsed().as_micros() as u32;
    if let Some(tx) = &guard.outbound_tx {
        let _ = tx.try_send(MobileOutbound::Pointer(PointerDatagram {
            seq,
            timestamp_us,
            x_norm: 0.5,
            y_norm: 0.5,
            mode: PointerMode::Laser,
            pressure: 255,
        }));
    }
    Ok(snapshot(&guard))
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub fn process_imu_sample(
    gx: f32,
    gy: f32,
    gz: f32,
    ax: f32,
    ay: f32,
    az: f32,
    dt_secs: f32,
    state: State<'_, Mutex<MobileControllerState>>,
) -> Result<Option<(f32, f32)>, MobileAppError> {
    let mut guard = state.lock().map_err(|_| MobileAppError::LockPoisoned)?;
    let Some((x, y)) = guard
        .air_mouse
        .process_imu([gx, gy, gz], [ax, ay, az], dt_secs)
    else {
        return Ok(None);
    };
    let mode = if guard.active_tool == Some(RadialTool::Spotlight) {
        guard.overlay_mode = OverlayMode::Spotlight;
        PointerMode::Spotlight
    } else {
        guard.overlay_mode = OverlayMode::Laser;
        PointerMode::Laser
    };
    let seq = guard.pointer_seq;
    guard.pointer_seq += 1;
    let timestamp_us = guard.pointer_origin.elapsed().as_micros() as u32;
    if let Some(tx) = &guard.outbound_tx {
        let _ = tx.try_send(MobileOutbound::Pointer(PointerDatagram {
            seq,
            timestamp_us,
            x_norm: x,
            y_norm: y,
            mode,
            pressure: 255,
        }));
    }
    Ok(Some((x, y)))
}

#[tauri::command]
pub fn set_floating_bubble_enabled(
    enabled: bool,
    app: tauri::AppHandle,
    state: State<'_, Mutex<MobileControllerState>>,
) -> Result<FloatingBubbleState, MobileAppError> {
    let bubble = app
        .volume_keys()
        .set_floating_bubble_enabled(enabled)
        .unwrap_or_default();
    let mut guard = state.lock().map_err(|_| MobileAppError::LockPoisoned)?;
    guard.floating_bubble_active = bubble.active;
    Ok(bubble)
}

#[tauri::command]
pub fn get_floating_bubble_state(app: tauri::AppHandle) -> FloatingBubbleState {
    app.volume_keys()
        .floating_bubble_state()
        .unwrap_or_default()
}
