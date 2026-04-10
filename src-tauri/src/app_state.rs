use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicI32};
use std::sync::{Arc, RwLock};

use crate::search::cache::SearchCache;
use crate::settings::AppSettings;
use crate::storage::Repository;

pub struct AppState {
    pub repository: Arc<Repository>,
    pub cache: Arc<SearchCache>,
    pub monitoring_enabled: Arc<AtomicBool>,
    pub previous_app_pid: Arc<AtomicI32>,
    pub settings: Arc<RwLock<AppSettings>>,
    pub settings_path: PathBuf,
}
