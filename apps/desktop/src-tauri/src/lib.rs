pub mod commands;
pub mod state;

use state::HostRuntimeState;
use std::sync::Mutex;

pub fn run() {
    tauri::Builder::default()
        .manage(Mutex::new(HostRuntimeState::default()))
        .invoke_handler(tauri::generate_handler![
            commands::get_host_status,
            commands::create_pairing_session,
            commands::execute_command,
            commands::update_overlay_pointer,
            commands::revoke_active_session,
            commands::revoke_device,
        ])
        .run(tauri::generate_context!())
        .expect("error while running SlideDeck Desktop Host");
}
