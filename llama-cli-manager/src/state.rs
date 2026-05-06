use crate::config::Config;
use crate::model::runner::ModelRunner;
use std::path::PathBuf;
use std::sync::Arc;

pub struct AppState {
    pub runner: parking_lot::Mutex<Option<Arc<ModelRunner>>>,
    pub config: Config,
    pub pid_file: PathBuf,
}

impl Clone for AppState {
    fn clone(&self) -> Self {
        Self {
            runner: parking_lot::Mutex::new(self.runner.lock().clone()),
            config: self.config.clone(),
            pid_file: self.pid_file.clone(),
        }
    }
}

impl AppState {
    pub fn new() -> Result<Self, Box<dyn std::error::Error + Send + Sync>> {
        let config = Config::load()?;

        let state_dir = dirs::data_local_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("llama-cli-manager");
        std::fs::create_dir_all(&state_dir)?;

        let pid_file = state_dir.join("runner.pid");

        Ok(Self {
            runner: parking_lot::Mutex::new(None),
            config,
            pid_file
        })
    }

    pub fn write_pid(&self, pid: u32) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        std::fs::write(&self.pid_file, pid.to_string())?;
        Ok(())
    }

    pub fn read_pid(&self) -> Result<Option<u32>, Box<dyn std::error::Error + Send + Sync>> {
        if self.pid_file.exists() {
            let pid_str = std::fs::read_to_string(&self.pid_file)?;
            Ok(Some(pid_str.trim().parse()?))
        } else {
            Ok(None)
        }
    }

    pub fn clear_pid(&self) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        if self.pid_file.exists() {
            std::fs::remove_file(&self.pid_file)?;
        }
        Ok(())
    }
}

pub struct GlobalState {
    inner: parking_lot::RwLock<Option<AppState>>,
}

impl GlobalState {
    pub fn new() -> Self {
        Self { inner: parking_lot::RwLock::new(None) }
    }

    pub fn set(&self, state: AppState) {
        *self.inner.write() = Some(state);
    }

    pub fn get(&self) -> Option<AppState> {
        self.inner.read().clone()
    }
}

lazy_static::lazy_static! {
    pub static ref GLOBAL_STATE: GlobalState = GlobalState::new();
}

pub fn init_state() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let state = AppState::new()?;
    GLOBAL_STATE.set(state);
    Ok(())
}

pub fn get_state() -> Option<AppState> {
    GLOBAL_STATE.get()
}
