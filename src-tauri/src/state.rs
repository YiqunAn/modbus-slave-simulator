use simulation_engine::runtime::SimulationRuntime;
use std::sync::Mutex;

pub struct AppState {
    pub runtime: Mutex<SimulationRuntime>,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            runtime: Mutex::new(SimulationRuntime::new()),
        }
    }
}
