use simulation_engine::events::TrafficEvent;
use simulation_engine::rules::SimulationRule;
use simulation_engine::runtime::SimulationRuntime;
use std::{
    collections::HashMap,
    env,
    fs::{self, File, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, RwLock,
        atomic::{AtomicBool, Ordering},
    },
    thread::JoinHandle,
};
use uuid::Uuid;

pub type RunningRuleSet = Arc<RwLock<Vec<SimulationRule>>>;

pub struct RunningSlave {
    stop: Arc<AtomicBool>,
    handles: Vec<JoinHandle<()>>,
    rules: RunningRuleSet,
}

impl RunningSlave {
    pub fn with_rules(
        stop: Arc<AtomicBool>,
        handle: JoinHandle<()>,
        rules: RunningRuleSet,
    ) -> Self {
        Self {
            stop,
            handles: vec![handle],
            rules,
        }
    }

    pub fn add_handle(&mut self, handle: JoinHandle<()>) {
        self.handles.push(handle);
    }

    pub fn update_rules(&self, rules: Vec<SimulationRule>) -> Result<(), String> {
        let mut running_rules = self
            .rules
            .write()
            .map_err(|_| "running rule lock poisoned".to_string())?;
        *running_rules = rules;
        Ok(())
    }

    pub fn stop(mut self) {
        self.stop.store(true, Ordering::Relaxed);
        for handle in self.handles.drain(..) {
            let _ = handle.join();
        }
    }
}

impl Drop for RunningSlave {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

pub struct AppState {
    pub runtime: Arc<Mutex<SimulationRuntime>>,
    pub running_slaves: Mutex<HashMap<Uuid, RunningSlave>>,
    pub traffic_events: Arc<Mutex<Vec<TrafficEvent>>>,
    pub traffic_log: Arc<TrafficLogStore>,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            runtime: Arc::new(Mutex::new(SimulationRuntime::new())),
            running_slaves: Mutex::new(HashMap::new()),
            traffic_events: Arc::new(Mutex::new(Vec::new())),
            traffic_log: Arc::new(TrafficLogStore::new(default_traffic_log_root())),
        }
    }
}

pub struct TrafficLogStore {
    root: PathBuf,
    state: Mutex<TrafficLogFileState>,
}

struct TrafficLogFileState {
    date: Option<String>,
    path: Option<PathBuf>,
    file: Option<File>,
}

impl TrafficLogStore {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self {
            root: root.into(),
            state: Mutex::new(TrafficLogFileState {
                date: None,
                path: None,
                file: None,
            }),
        }
    }

    pub fn current_path(&self) -> PathBuf {
        self.path_for_date(&chrono::Utc::now().format("%Y-%m-%d").to_string())
    }

    pub fn append(&self, event: &TrafficEvent) -> Result<PathBuf, String> {
        fs::create_dir_all(&self.root).map_err(|error| error.to_string())?;
        let date = event.at.format("%Y-%m-%d").to_string();
        let path = self.path_for_date(&date);
        let mut state = self
            .state
            .lock()
            .map_err(|_| "traffic log lock poisoned".to_string())?;

        if state.date.as_deref() != Some(&date) || state.file.is_none() {
            state.file = Some(open_append_file(&path).map_err(|error| error.to_string())?);
            state.date = Some(date);
            state.path = Some(path.clone());
        }

        let line = serde_json::to_string(event).map_err(|error| error.to_string())?;
        let file = state
            .file
            .as_mut()
            .ok_or_else(|| "traffic log file is not open".to_string())?;
        writeln!(file, "{line}").map_err(|error| error.to_string())?;
        Ok(path)
    }

    fn path_for_date(&self, date: &str) -> PathBuf {
        self.root.join(format!("traffic-{date}.jsonl"))
    }
}

fn open_append_file(path: &Path) -> std::io::Result<File> {
    OpenOptions::new().create(true).append(true).open(path)
}

fn default_traffic_log_root() -> PathBuf {
    if let Some(path) = env::var_os("LOCALAPPDATA") {
        return PathBuf::from(path)
            .join("Modbus Slave Simulator")
            .join("logs");
    }
    if let Some(path) = env::var_os("APPDATA") {
        return PathBuf::from(path)
            .join("Modbus Slave Simulator")
            .join("logs");
    }
    if let Some(path) = env::var_os("HOME") {
        return PathBuf::from(path)
            .join(".local")
            .join("share")
            .join("modbus-slave-simulator")
            .join("logs");
    }

    PathBuf::from("logs")
}

#[cfg(test)]
mod tests {
    use super::TrafficLogStore;
    use chrono::{DateTime, Utc};
    use simulation_engine::events::{TrafficEvent, TrafficStatus};
    use uuid::Uuid;

    #[test]
    fn appends_traffic_events_to_daily_jsonl_file() {
        let root = std::env::temp_dir().join(format!("modbus-logs-{}", Uuid::new_v4()));
        let logger = TrafficLogStore::new(root.clone());
        let event = TrafficEvent {
            id: Uuid::nil(),
            at: DateTime::<Utc>::UNIX_EPOCH,
            slave_id: Uuid::nil(),
            unit_id: 1,
            function_code: 0x10,
            request_hex: "01 10 00 00".into(),
            response_hex: "01 10 00 00".into(),
            elapsed_ms: 3,
            status: TrafficStatus::Ok,
        };

        let path = logger.append(&event).unwrap();

        assert_eq!(path, root.join("traffic-1970-01-01.jsonl"));
        let contents = std::fs::read_to_string(&path).unwrap();
        assert!(contents.contains("\"request_hex\":\"01 10 00 00\""));
        assert!(contents.ends_with('\n'));

        let _ = std::fs::remove_dir_all(root);
    }
}
