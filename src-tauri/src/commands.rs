use crate::state::AppState;
use simulation_engine::model::SlaveConfig;
use simulation_engine::runtime::SimulationRuntime;
use tauri::State;

fn add_tcp_slave_to_runtime(
    runtime: &mut SimulationRuntime,
    name: String,
    unit_id: u8,
    port: u16,
) -> String {
    runtime
        .add_slave(SlaveConfig::tcp(name, unit_id, port))
        .to_string()
}

#[tauri::command]
pub fn create_tcp_slave(
    state: State<'_, AppState>,
    name: String,
    unit_id: u8,
    port: u16,
) -> Result<String, String> {
    let mut runtime = state
        .runtime
        .lock()
        .map_err(|_| "runtime lock poisoned".to_string())?;
    Ok(add_tcp_slave_to_runtime(&mut runtime, name, unit_id, port))
}

#[tauri::command]
pub fn get_slave_count(state: State<'_, AppState>) -> Result<usize, String> {
    let runtime = state
        .runtime
        .lock()
        .map_err(|_| "runtime lock poisoned".to_string())?;
    Ok(runtime.slave_count())
}

#[cfg(test)]
mod tests {
    use super::add_tcp_slave_to_runtime;
    use simulation_engine::runtime::SimulationRuntime;

    #[test]
    fn add_tcp_slave_to_runtime_returns_id_and_increments_count() {
        let mut runtime = SimulationRuntime::new();

        let id = add_tcp_slave_to_runtime(&mut runtime, "PLC simulator".into(), 1, 1502);

        assert!(!id.is_empty());
        assert_eq!(runtime.slave_count(), 1);
    }
}
