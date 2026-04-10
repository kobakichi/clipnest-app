use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicI64};
use std::sync::{Arc, RwLock};

use crate::search::cache::SearchCache;
use crate::settings::AppSettings;
use crate::storage::Repository;

pub struct AppState {
    pub repository: Arc<Repository>,
    pub cache: Arc<SearchCache>,
    pub monitoring_enabled: Arc<AtomicBool>,
    pub previous_app_pid: Arc<AtomicI32>,
    /// PID を記録した Unix タイムスタンプ (秒)。PID 再利用攻撃対策。
    pub previous_app_recorded_at: Arc<AtomicI64>,
    pub settings: Arc<RwLock<AppSettings>>,
    pub settings_path: PathBuf,
}
