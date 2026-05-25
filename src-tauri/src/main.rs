mod commands;
pub mod events;
mod state;

use state::AppState;

fn main() {
    tauri::Builder::default()
        .manage(AppState::default())
        .invoke_handler(tauri::generate_handler![
            commands::create_tcp_slave,
            commands::get_slave_count,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
