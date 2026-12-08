#![allow(clippy::needless_pass_by_value)]

use crate::state::HostRuntimeState;
use qrcode::render::svg;
use qrcode::QrCode;
use rc_crypto::{PairingSession, DEFAULT_PAIRING_TTL_SECS};
use rc_network::{TrustedDevice, TrustedDeviceStore};
use rc_presentation::CommandDispatcher;
use rc_protocol::{BlankMode, ControlCommand, OverlayMode, PointerDatagram, PointerMode};
use serde::Serialize;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{Emitter, State};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum AppError {
    #[error("state lock poisoned")]
    LockPoisoned,
    #[error("presentation error: {0}")]
    Presentation(#[from] rc_presentation::PresentationError),
    #[error("network error: {0}")]
    Network(#[from] rc_network::NetworkError),
    #[error("QR code generation error: {0}")]
    QrCode(String),
    #[error("unknown command: {0}")]
    UnknownCommand(String),
}

impl Serialize for AppError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::ser::Serializer,
    {
        serializer.serialize_str(&self.to_string())
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SlideStateDto {
    pub app_name: String,
    pub current_slide: u16,
    pub total_slides: u16,
    pub is_presenting: bool,
    pub blank_mode: Option<BlankMode>,
    pub overlay_mode: OverlayMode,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HostStatusDto {
    pub session_state: String,
    pub connected_device: Option<String>,
    pub active_adapter: String,
    pub slide_state: SlideStateDto,
    pub audit_trail: Vec<String>,
    pub trusted_devices: Vec<TrustedDevice>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PairingBundleDto {
    pub host_name: String,
    pub host_addr: String,
    pub port: u16,
    pub pin_code: String,
    pub pubkey_fingerprint: String,
    pub expires_at_unix: u64,
    pub qr_uri: String,
    pub qr_svg: String,
}

fn build_status(guard: &HostRuntimeState) -> HostStatusDto {
    let slide = guard.snapshot_slide_state();
    let active_adapter = guard
        .registry
        .active()
        .map_or_else(|| "None".to_string(), |a| a.display_name().to_string());

    HostStatusDto {
        session_state: guard.session.state().as_str().to_string(),
        connected_device: guard.session.device_id().map(ToString::to_string),
        active_adapter,
        slide_state: SlideStateDto {
            app_name: slide.app_name,
            current_slide: slide.current_slide,
            total_slides: slide.total_slides,
            is_presenting: slide.is_presenting,
            blank_mode: slide.blank_mode,
            overlay_mode: slide.overlay_mode,
        },
        audit_trail: guard.audit_trail.clone(),
        trusted_devices: guard.trust_store.list_devices(),
    }
}

#[tauri::command]
pub fn get_host_status(
    state: State<'_, Mutex<HostRuntimeState>>,
) -> Result<HostStatusDto, AppError> {
    let guard = state.lock().map_err(|_| AppError::LockPoisoned)?;
    Ok(build_status(&guard))
}

#[tauri::command]
pub fn create_pairing_session(
    state: State<'_, Mutex<HostRuntimeState>>,
) -> Result<PairingBundleDto, AppError> {
    let mut guard = state.lock().map_err(|_| AppError::LockPoisoned)?;
    let now_unix = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());

    let session = PairingSession::create(
        "SlideDeck-Host",
        "127.0.0.1",
        47890,
        now_unix,
        DEFAULT_PAIRING_TTL_SECS,
    );
    let b = session.bundle().clone();
    let code = QrCode::new(b.qr_uri.as_bytes()).map_err(|e| AppError::QrCode(e.to_string()))?;
    let qr_svg = code
        .render::<svg::Color<'_>>()
        .min_dimensions(180, 180)
        .dark_color(svg::Color("#09090b"))
        .light_color(svg::Color("#ffffff"))
        .build();

    guard.session.begin_pairing()?;
    guard.active_pairing = Some(session);
    guard
        .audit_trail
        .push("Created QR/PIN pairing session".to_string());

    Ok(PairingBundleDto {
        host_name: b.host_name,
        host_addr: b.host_addr,
        port: b.port,
        pin_code: b.pin_code,
        pubkey_fingerprint: b.pubkey_fingerprint,
        expires_at_unix: b.expires_at_unix,
        qr_uri: b.qr_uri,
        qr_svg,
    })
}

#[tauri::command]
pub fn execute_command(
    command: String,
    state: State<'_, Mutex<HostRuntimeState>>,
) -> Result<HostStatusDto, AppError> {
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
        _ => return Err(AppError::UnknownCommand(command)),
    };

    let mut guard = state.lock().map_err(|_| AppError::LockPoisoned)?;
    let dispatcher = CommandDispatcher::new(&guard.registry, &guard.overlay_port);
    dispatcher.dispatch(&parsed)?;
    guard.audit_trail.push(format!("Executed {command}"));
    Ok(build_status(&guard))
}

#[tauri::command]
pub fn update_overlay_pointer(
    x_norm: f32,
    y_norm: f32,
    mode: PointerMode,
    app: tauri::AppHandle,
    state: State<'_, Mutex<HostRuntimeState>>,
) -> Result<(), AppError> {
    let guard = state.lock().map_err(|_| AppError::LockPoisoned)?;
    let snapshot = {
        let mut scene = guard
            .overlay_scene
            .lock()
            .map_err(|_| AppError::LockPoisoned)?;
        scene.apply_datagram(&PointerDatagram {
            seq: 1,
            timestamp_us: 8_333,
            x_norm,
            y_norm,
            mode,
            pressure: 255,
        });
        scene.snapshot()
    };
    let _ = app.emit("overlay-frame", snapshot);
    Ok(())
}

#[tauri::command]
pub fn revoke_active_session(
    state: State<'_, Mutex<HostRuntimeState>>,
) -> Result<HostStatusDto, AppError> {
    let mut guard = state.lock().map_err(|_| AppError::LockPoisoned)?;
    if let Some(dev_id) = guard.session.device_id().map(ToString::to_string) {
        let _ = guard.trust_store.revoke_device(&dev_id);
    }
    guard.session.revoke();
    guard.active_pairing = None;
    guard
        .audit_trail
        .push("Session revoked via Kill-Switch".to_string());
    Ok(build_status(&guard))
}

#[tauri::command]
pub fn revoke_device(
    device_id: String,
    state: State<'_, Mutex<HostRuntimeState>>,
) -> Result<HostStatusDto, AppError> {
    let mut guard = state.lock().map_err(|_| AppError::LockPoisoned)?;
    guard.trust_store.revoke_device(&device_id)?;
    if guard.session.device_id() == Some(device_id.as_str()) {
        guard.session.revoke();
    }
    guard
        .audit_trail
        .push(format!("Revoked device {device_id}"));
    Ok(build_status(&guard))
}
