#![allow(clippy::needless_pass_by_value)]
#![allow(clippy::used_underscore_binding)]

use crate::state::HostRuntimeState;
use qrcode::render::svg;
use qrcode::QrCode;
use rc_crypto::{PairingSession, DEFAULT_PAIRING_TTL_SECS};
use rc_network::{LanHostServer, TrustedDevice, TrustedDeviceStore};
use rc_overlay::{select_monitor, MonitorInfo, OverlayFrameSnapshot};
use rc_presentation::CommandDispatcher;
use rc_protocol::{
    BlankMode, ControlCommand, HostEvent, OverlayMode, PointerDatagram, PointerMode,
};
use serde::Serialize;
use std::sync::{Arc, Mutex};
use std::time::{Instant, SystemTime, UNIX_EPOCH};
use tauri::{Emitter, Manager, State};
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
    #[error("monitor not found: {0}")]
    MonitorNotFound(String),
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
    pub selected_monitor_id: Option<String>,
    pub overlay_click_through: bool,
    pub lan_port: Option<u16>,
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
        selected_monitor_id: guard.selected_monitor_id.clone(),
        overlay_click_through: guard.overlay_click_through,
        lan_port: guard.lan_port,
    }
}

fn apply_overlay_window_state(app: &tauri::AppHandle, mode: OverlayMode) {
    if let Some(overlay) = app.get_webview_window("overlay") {
        let _ = overlay.set_ignore_cursor_events(true);
        let _ = overlay.set_always_on_top(true);
        if mode == OverlayMode::Hidden {
            let _ = overlay.hide();
        } else {
            let _ = overlay.show();
        }
    }
}

fn emit_overlay_snapshot(app: &tauri::AppHandle, snapshot: &OverlayFrameSnapshot) {
    if let Some(overlay) = app.get_webview_window("overlay") {
        let _ = overlay.emit("overlay-frame", snapshot);
    }
}

fn collect_monitors(app: &tauri::AppHandle) -> Vec<MonitorInfo> {
    let window = app
        .get_webview_window("overlay")
        .or_else(|| app.get_webview_window("main"));
    let Some(win) = window else {
        return Vec::new();
    };
    let primary_pos = win.primary_monitor().ok().flatten().map(|m| *m.position());
    let Ok(monitors) = win.available_monitors() else {
        return Vec::new();
    };
    monitors
        .into_iter()
        .enumerate()
        .map(|(idx, m)| {
            let pos = *m.position();
            let size = *m.size();
            let name = m
                .name()
                .cloned()
                .unwrap_or_else(|| format!("Display {}", idx + 1));
            let is_primary = primary_pos.is_some_and(|p| p.x == pos.x && p.y == pos.y);
            MonitorInfo {
                id: format!("monitor-{idx}-{name}"),
                name,
                x: pos.x,
                y: pos.y,
                width: size.width,
                height: size.height,
                scale_factor: m.scale_factor(),
                is_primary,
            }
        })
        .collect()
}

#[tauri::command]
pub fn get_host_status(
    state: State<'_, Mutex<HostRuntimeState>>,
) -> Result<HostStatusDto, AppError> {
    let guard = state.lock().map_err(|_| AppError::LockPoisoned)?;
    Ok(build_status(&guard))
}

#[tauri::command]
pub fn list_monitors(app: tauri::AppHandle) -> Vec<MonitorInfo> {
    collect_monitors(&app)
}

#[tauri::command]
pub fn set_overlay_monitor(
    monitor_id: String,
    app: tauri::AppHandle,
    state: State<'_, Mutex<HostRuntimeState>>,
) -> Result<HostStatusDto, AppError> {
    let monitors = collect_monitors(&app);
    let chosen = select_monitor(&monitors, Some(&monitor_id))
        .filter(|m| m.id == monitor_id)
        .cloned()
        .ok_or_else(|| AppError::MonitorNotFound(monitor_id.clone()))?;

    if let Some(overlay) = app.get_webview_window("overlay") {
        let _ = overlay.set_ignore_cursor_events(true);
        let _ = overlay.set_always_on_top(true);
        let _ = overlay.set_position(tauri::Position::Physical(tauri::PhysicalPosition::new(
            chosen.x, chosen.y,
        )));
        let _ = overlay.set_size(tauri::Size::Physical(tauri::PhysicalSize::new(
            chosen.width,
            chosen.height,
        )));
    }

    let mut guard = state.lock().map_err(|_| AppError::LockPoisoned)?;
    guard.selected_monitor_id = Some(chosen.id);
    guard.overlay_click_through = true;
    guard
        .audit_trail
        .push(format!("Overlay bound to monitor {}", chosen.name));
    Ok(build_status(&guard))
}

#[tauri::command]
pub fn set_overlay_mode(
    mode: OverlayMode,
    app: tauri::AppHandle,
    state: State<'_, Mutex<HostRuntimeState>>,
) -> Result<HostStatusDto, AppError> {
    let guard = state.lock().map_err(|_| AppError::LockPoisoned)?;
    let snapshot = {
        let mut scene = guard
            .overlay_scene
            .lock()
            .map_err(|_| AppError::LockPoisoned)?;
        scene.set_mode(mode);
        scene.snapshot()
    };
    apply_overlay_window_state(&app, snapshot.mode);
    emit_overlay_snapshot(&app, &snapshot);
    Ok(build_status(&guard))
}

#[tauri::command]
pub fn adjust_spotlight_radius(
    delta: f32,
    app: tauri::AppHandle,
    state: State<'_, Mutex<HostRuntimeState>>,
) -> Result<(), AppError> {
    let guard = state.lock().map_err(|_| AppError::LockPoisoned)?;
    let snapshot = {
        let mut scene = guard
            .overlay_scene
            .lock()
            .map_err(|_| AppError::LockPoisoned)?;
        scene.adjust_spotlight_radius(delta);
        scene.snapshot()
    };
    emit_overlay_snapshot(&app, &snapshot);
    Ok(())
}

fn spawn_lan_host_task(
    app_handle: tauri::AppHandle,
    server: LanHostServer,
    pairing: PairingSession,
    trust_store: Arc<rc_network::InMemoryTrustStore>,
    overlay_scene: Arc<Mutex<rc_overlay::OverlayScene>>,
    mut shutdown_rx: tokio::sync::watch::Receiver<bool>,
    now_unix: u64,
) {
    tauri::async_runtime::spawn(async move {
        let accept_res = tokio::select! {
            _ = shutdown_rx.changed() => return,
            res = server.accept_and_pair(pairing, trust_store.as_ref(), now_unix) => res,
        };
        let Ok(host_session) = accept_res else {
            return;
        };

        let (mut ctrl, mut ptr) = host_session.into_split();
        let mut ptr_shutdown = shutdown_rx.clone();
        let ptr_app = app_handle.clone();
        let ptr_scene = Arc::clone(&overlay_scene);
        let origin = Instant::now();

        let initial_events = {
            let state_ref = app_handle.state::<Mutex<HostRuntimeState>>();
            state_ref
                .lock()
                .map_or_else(|_| Vec::new(), |mut guard| guard.collect_sync_events())
        };
        for ev in initial_events {
            if ctrl.send_event(ev).await.is_err() {
                return;
            }
        }

        tauri::async_runtime::spawn(async move {
            loop {
                let now_us = origin.elapsed().as_micros() as u64;
                let dg_res = tokio::select! {
                    _ = ptr_shutdown.changed() => break,
                    res = ptr.recv_pointer_datagram(now_us) => res,
                };
                let Ok(dg) = dg_res else {
                    continue;
                };
                let snapshot = {
                    let Ok(mut scene) = ptr_scene.lock() else {
                        break;
                    };
                    scene.apply_datagram(&dg);
                    scene.snapshot()
                };
                apply_overlay_window_state(&ptr_app, snapshot.mode);
                emit_overlay_snapshot(&ptr_app, &snapshot);
            }
        });

        loop {
            let now_us = origin.elapsed().as_micros() as u64;
            let cmd_res = tokio::select! {
                _ = shutdown_rx.changed() => break,
                res = ctrl.recv_command(now_us) => res,
            };
            let Ok(cmd) = cmd_res else {
                break;
            };
            let state_ref = app_handle.state::<Mutex<HostRuntimeState>>();
            let (snapshot, events) = {
                let Ok(mut guard) = state_ref.lock() else {
                    break;
                };
                let dispatcher = CommandDispatcher::new(&guard.registry, &guard.overlay_port);
                let mut outgoing = Vec::new();
                match dispatcher.dispatch(&cmd) {
                    Ok(Some(nonce)) => {
                        outgoing.push(HostEvent::Pong(nonce));
                    }
                    Ok(None) => {
                        guard.audit_trail.push(format!("LAN Command: {cmd:?}"));
                        outgoing.extend(guard.collect_sync_events());
                    }
                    Err(_) => {}
                }
                let snap = guard.overlay_scene.lock().ok().map(|s| s.snapshot());
                (snap, outgoing)
            };
            if let Some(snap) = snapshot {
                apply_overlay_window_state(&app_handle, snap.mode);
                emit_overlay_snapshot(&app_handle, &snap);
            }
            for ev in events {
                if ctrl.send_event(ev).await.is_err() {
                    return;
                }
            }
        }
    });
}

#[tauri::command]
pub async fn create_pairing_session(
    app: tauri::AppHandle,
    state: State<'_, Mutex<HostRuntimeState>>,
) -> Result<PairingBundleDto, AppError> {
    let server = match LanHostServer::bind("0.0.0.0:0").await {
        Ok(s) => s,
        Err(_) => LanHostServer::bind("127.0.0.1:0").await?,
    };
    let lan_port = server.local_addr().port();

    let now_unix = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());

    let session = PairingSession::create(
        "SlideDeck-Host",
        "127.0.0.1",
        lan_port,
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

    let (shutdown_tx, shutdown_rx) = tokio::sync::watch::channel(false);
    let (trust_store, overlay_scene, pairing_for_task) = {
        let mut guard = state.lock().map_err(|_| AppError::LockPoisoned)?;
        if let Some(prev_tx) = guard.lan_shutdown.take() {
            let _ = prev_tx.send(true);
        }
        guard.session.begin_pairing()?;
        guard.active_pairing = Some(session);
        guard.lan_port = Some(lan_port);
        guard.lan_shutdown = Some(shutdown_tx);
        guard
            .audit_trail
            .push(format!("Created QR/PIN pairing session on port {lan_port}"));
        (
            Arc::clone(&guard.trust_store),
            Arc::clone(&guard.overlay_scene),
            guard.active_pairing.take(),
        )
    };

    if let Some(pairing) = pairing_for_task {
        spawn_lan_host_task(
            app,
            server,
            pairing,
            trust_store,
            overlay_scene,
            shutdown_rx,
            now_unix,
        );
    }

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
    app: tauri::AppHandle,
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

    let (status, snapshot) = {
        let mut guard = state.lock().map_err(|_| AppError::LockPoisoned)?;
        let dispatcher = CommandDispatcher::new(&guard.registry, &guard.overlay_port);
        dispatcher.dispatch(&parsed)?;
        guard.audit_trail.push(format!("Executed {command}"));
        let snap = guard.overlay_scene.lock().ok().map(|s| s.snapshot());
        (build_status(&guard), snap)
    };
    if let Some(snap) = snapshot {
        apply_overlay_window_state(&app, snap.mode);
        emit_overlay_snapshot(&app, &snap);
    }
    Ok(status)
}

#[tauri::command]
pub fn update_overlay_pointer(
    x_norm: f32,
    y_norm: f32,
    mode: PointerMode,
    app: tauri::AppHandle,
    state: State<'_, Mutex<HostRuntimeState>>,
) -> Result<(), AppError> {
    let mut guard = state.lock().map_err(|_| AppError::LockPoisoned)?;
    let seq = guard.pointer_seq;
    guard.pointer_seq += 1;
    let timestamp_us = guard.pointer_origin.elapsed().as_micros() as u32;
    let snapshot = {
        let mut scene = guard
            .overlay_scene
            .lock()
            .map_err(|_| AppError::LockPoisoned)?;
        scene.apply_datagram(&PointerDatagram {
            seq,
            timestamp_us,
            x_norm,
            y_norm,
            mode,
            pressure: 255,
        });
        scene.snapshot()
    };
    apply_overlay_window_state(&app, snapshot.mode);
    emit_overlay_snapshot(&app, &snapshot);
    Ok(())
}

#[tauri::command]
pub fn revoke_active_session(
    app: tauri::AppHandle,
    state: State<'_, Mutex<HostRuntimeState>>,
) -> Result<HostStatusDto, AppError> {
    let (status, snapshot) = {
        let mut guard = state.lock().map_err(|_| AppError::LockPoisoned)?;
        if let Some(tx) = guard.lan_shutdown.take() {
            let _ = tx.send(true);
        }
        if let Some(dev_id) = guard.session.device_id().map(ToString::to_string) {
            let _ = guard.trust_store.revoke_device(&dev_id);
        }
        guard.session.revoke();
        guard.active_pairing = None;
        guard.lan_port = None;
        guard
            .audit_trail
            .push("Session revoked via Kill-Switch".to_string());
        let snap = guard.overlay_scene.lock().ok().map(|mut scene| {
            scene.set_mode(OverlayMode::Hidden);
            scene.snapshot()
        });
        (build_status(&guard), snap)
    };
    if let Some(snap) = snapshot {
        apply_overlay_window_state(&app, snap.mode);
        emit_overlay_snapshot(&app, &snap);
    }
    Ok(status)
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
