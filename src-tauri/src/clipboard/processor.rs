use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tauri::{AppHandle, Emitter};
use tokio::sync::mpsc;
use zeroize::Zeroizing;

use super::detector::{SensitivityDetector, SensitivityLevel};
use super::monitor::{ClipboardContent, ClipboardEvent};
use crate::storage::Repository;

/// ClipboardEvent → 機密検査 → Storage のパイプライン
pub struct ClipboardProcessor {
    detector: Arc<SensitivityDetector>,
    repository: Arc<Repository>,
    app: AppHandle,
    monitoring_enabled: Arc<AtomicBool>,
}

impl ClipboardProcessor {
    pub fn new(
        detector: Arc<SensitivityDetector>,
        repository: Arc<Repository>,
        app: AppHandle,
        monitoring_enabled: Arc<AtomicBool>,
    ) -> Self {
        Self {
            detector,
            repository,
            app,
            monitoring_enabled,
        }
    }

    pub fn run(self, mut rx: mpsc::Receiver<ClipboardEvent>) {
        tokio::spawn(async move {
            while let Some(event) = rx.recv().await {
                // モニタリング無効時 (ペースト中など) はスキップ
                if !self.monitoring_enabled.load(Ordering::Relaxed) {
                    continue;
                }

                // ソースアプリによるブロック判定
                if let Some(ref bundle_id) = event.source_bundle_id {
                    if self.detector.is_blocked_source(bundle_id) {
                        log::info!("Blocked clipboard from: {}", bundle_id);
                        continue;
                    }
                }

                let saved = match event.content {
                    ClipboardContent::Text(text) => {
                        self.process_text(text, event.source_bundle_id, event.timestamp)
                            .await
                    }
                    ClipboardContent::Image(data) => {
                        self.process_image(data, event.source_bundle_id, event.timestamp)
                            .await
                    }
                };

                // 保存成功したらフロントエンドにイベント送信 → 自動更新
                if saved {
                    let _ = self.app.emit("clip-added", ());
                }
            }
        });
    }

    /// 保存成功したら true を返す
    async fn process_text(
        &self,
        text: Zeroizing<String>,
        source_app: Option<String>,
        timestamp: chrono::DateTime<chrono::Utc>,
    ) -> bool {
        let level = self.detector.classify(&text);
        if let SensitivityLevel::Sensitive(kind) = &level {
            log::info!("Sensitive content detected ({:?}), discarding", kind);
            return false;
        }

        match self
            .repository
            .insert_text(text, source_app, timestamp)
            .await
        {
            Ok(id) => {
                log::debug!("Saved text clip id={}", id);
                true
            }
            Err(e) => {
                log::error!("Failed to save text clip: {}", e);
                false
            }
        }
    }

    async fn process_image(
        &self,
        data: Vec<u8>,
        source_app: Option<String>,
        timestamp: chrono::DateTime<chrono::Utc>,
    ) -> bool {
        match self
            .repository
            .insert_image(data, source_app, timestamp)
            .await
        {
            Ok(id) => {
                log::debug!("Saved image clip id={}", id);
                true
            }
            Err(e) => {
                log::error!("Failed to save image clip: {}", e);
                false
            }
        }
    }
}
