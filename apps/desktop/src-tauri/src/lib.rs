pub mod commands;
pub mod state;

use state::HostRuntimeState;
use std::sync::Mutex;
use tauri::Manager;

pub fn run() {
    tauri::Builder::default()
        .manage(Mutex::new(HostRuntimeState::default()))
        .setup(|app| {
            if let Some(overlay) = app.get_webview_window("overlay") {
                let _ = overlay.set_ignore_cursor_events(true);
                let _ = overlay.set_always_on_top(true);
                if let Ok(Some(primary)) = overlay.primary_monitor() {
                    let _ = overlay.set_position(tauri::Position::Physical(*primary.position()));
                    let _ = overlay.set_size(tauri::Size::Physical(*primary.size()));
                }
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_host_status,
            commands::create_pairing_session,
            commands::execute_command,
            commands::list_monitors,
            commands::set_overlay_monitor,
            commands::set_overlay_mode,
            commands::adjust_spotlight_radius,
            commands::update_overlay_pointer,
            commands::revoke_active_session,
            commands::revoke_device,
        ])
        .run(tauri::generate_context!())
        .expect("error while running SlideDeck Desktop Host");
}
