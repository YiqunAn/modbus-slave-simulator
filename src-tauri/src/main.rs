mod commands;
pub mod events;
mod state;

use state::AppState;

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(AppState::default())
        .invoke_handler(tauri::generate_handler![
            commands::create_tcp_slave,
            commands::create_rtu_slave,
            commands::get_traffic_log_info,
            commands::get_slave_count,
            commands::list_serial_ports,
            commands::list_slaves,
            commands::list_traffic_events,
            commands::open_project,
            commands::read_data_area,
            commands::read_holding_registers,
            commands::save_project,
            commands::start_slave,
            commands::stop_slave,
            commands::test_rtu_port,
            commands::write_data_value,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
