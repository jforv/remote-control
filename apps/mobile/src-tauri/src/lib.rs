pub mod commands;
pub mod state;

use state::MobileControllerState;
use std::sync::Mutex;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_volume_keys::init())
        .manage(Mutex::new(MobileControllerState::default()))
        .invoke_handler(tauri::generate_handler![
            commands::get_controller_status,
            commands::set_interaction_mode,
            commands::set_volume_nav_enabled,
            commands::set_gesture_binding,
            commands::select_radial_tool,
            commands::classify_radial_fab,
            commands::dispatch_gesture_trigger,
            commands::dispatch_volume_event,
            commands::parse_qr_pairing_uri,
            commands::get_discovered_hosts,
            commands::send_pointer_sample,
            commands::connect_host,
            commands::start_timer,
            commands::pause_timer,
            commands::reset_timer,
            commands::set_timer_target,
            commands::set_air_mouse_enabled,
            commands::recenter_air_mouse,
            commands::process_imu_sample,
            commands::set_floating_bubble_enabled,
            commands::get_floating_bubble_state,
        ])
        .run(tauri::generate_context!())
        .expect("error while running SlideDeck Mobile Controller");
}
