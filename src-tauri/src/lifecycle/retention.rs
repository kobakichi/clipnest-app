use std::sync::{Arc, RwLock};
use std::time::Duration;
use tokio::time;

use crate::settings::AppSettings;
use crate::storage::Repository;

/// バックグラウンドで定期的に古いクリップを削除する
pub fn start_retention_task(repository: Arc<Repository>, settings: Arc<RwLock<AppSettings>>) {
    tokio::spawn(async move {
        let mut interval = time::interval(Duration::from_secs(3600));

        loop {
            interval.tick().await;

            let (max_items, max_age_days) = {
                let s = settings.read().unwrap();
                (s.max_items, s.max_age_days)
            };

            match repository.delete_old(max_items, max_age_days).await {
                Ok(n) if n > 0 => log::info!("Retention: removed {} old clips", n),
                Ok(_) => {}
                Err(e) => log::error!("Retention error: {}", e),
            }

            match repository.list_image_filenames().await {
                Ok(valid) => log::debug!("Retention: {} valid image files", valid.len()),
                Err(e) => log::error!("Retention image list error: {}", e),
            }
        }
    });
}
