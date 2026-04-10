use chrono::{DateTime, Utc};
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::mpsc;
use zeroize::Zeroizing;

#[derive(Debug, Clone)]
pub enum ContentType {
    PlainText,
    Image { width: u32, height: u32 },
}

#[derive(Debug)]
pub struct ClipboardEvent {
    pub content: ClipboardContent,
    pub source_bundle_id: Option<String>,
    pub timestamp: DateTime<Utc>,
}

#[derive(Debug)]
pub enum ClipboardContent {
    Text(Zeroizing<String>),
    Image(Vec<u8>), // PNG bytes
}

pub struct ClipboardMonitor {
    running: Arc<AtomicBool>,
}

impl ClipboardMonitor {
    /// NSPasteboardのchangeCountをポーリングして変更を検知する
    /// CGEventTapは使用しない (キーロガーリスク回避)
    pub fn start(tx: mpsc::Sender<ClipboardEvent>, interval_ms: u64) -> Self {
        let running = Arc::new(AtomicBool::new(true));
        let running_clone = running.clone();

        tokio::spawn(async move {
            let last_change_count = Arc::new(AtomicI64::new(-1));

            loop {
                if !running_clone.load(Ordering::Relaxed) {
                    break;
                }

                let lcc = last_change_count.clone();
                let tx_clone = tx.clone();

                // macOS API呼び出しはブロッキングなのでspawn_blockingで実行
                let result = tokio::task::spawn_blocking(move || poll_pasteboard(lcc)).await;

                match result {
                    Ok(Some(event)) => {
                        let _ = tx_clone.send(event).await;
                    }
                    Ok(None) => {} // 変更なし
                    Err(e) => {
                        log::error!("Pasteboard poll error: {}", e);
                    }
                }

                tokio::time::sleep(Duration::from_millis(interval_ms)).await;
            }
        });

        Self { running }
    }

    pub fn stop(&self) {
        self.running.store(false, Ordering::Relaxed);
    }
}

#[cfg(target_os = "macos")]
fn poll_pasteboard(last_count: Arc<AtomicI64>) -> Option<ClipboardEvent> {
    use objc2_app_kit::NSPasteboard;
    use objc2_foundation::NSString;

    let pb = unsafe { NSPasteboard::generalPasteboard() };
    let current_count = unsafe { pb.changeCount() };
    let prev = last_count.load(Ordering::Relaxed);

    if prev == current_count as i64 {
        return None;
    }

    last_count.store(current_count as i64, Ordering::Relaxed);

    // 初回は記録のみ
    if prev == -1 {
        return None;
    }

    // コピー元アプリのBundle IDを取得
    let source_bundle_id = get_source_bundle_id();

    // テキスト取得を優先
    let text = unsafe { pb.stringForType(&NSString::from_str("public.utf8-plain-text")) };

    if let Some(text_ns) = text {
        let content = Zeroizing::new(text_ns.to_string());
        if !content.is_empty() {
            return Some(ClipboardEvent {
                content: ClipboardContent::Text(content),
                source_bundle_id,
                timestamp: Utc::now(),
            });
        }
    }

    // 画像取得
    let image_data = get_image_from_pasteboard(&pb);
    if let Some(data) = image_data {
        return Some(ClipboardEvent {
            content: ClipboardContent::Image(data),
            source_bundle_id,
            timestamp: Utc::now(),
        });
    }

    None
}

#[cfg(target_os = "macos")]
fn get_source_bundle_id() -> Option<String> {
    use objc2_app_kit::NSWorkspace;

    let workspace = unsafe { NSWorkspace::sharedWorkspace() };
    let app = unsafe { workspace.frontmostApplication() };

    app.and_then(|a| {
        let bundle_id = unsafe { a.bundleIdentifier() };
        bundle_id.map(|id| id.to_string())
    })
}

#[cfg(target_os = "macos")]
fn get_image_from_pasteboard(pb: &objc2_app_kit::NSPasteboard) -> Option<Vec<u8>> {
    use objc2_foundation::NSString;

    let png_type = unsafe { pb.dataForType(&NSString::from_str("public.png")) };
    if let Some(data) = png_type {
        let bytes: &[u8] = unsafe { data.bytes() };
        return Some(bytes.to_vec());
    }

    let tiff_type = unsafe { pb.dataForType(&NSString::from_str("public.tiff")) };
    if let Some(data) = tiff_type {
        let bytes: &[u8] = unsafe { data.bytes() };
        return convert_tiff_to_png(bytes);
    }

    None
}

#[cfg(target_os = "macos")]
fn convert_tiff_to_png(tiff_bytes: &[u8]) -> Option<Vec<u8>> {
    use std::io::Cursor;

    let img = image::load(Cursor::new(tiff_bytes), image::ImageFormat::Tiff).ok()?;
    let mut png_bytes = Vec::new();
    img.write_to(&mut Cursor::new(&mut png_bytes), image::ImageFormat::Png)
        .ok()?;
    Some(png_bytes)
}

#[cfg(not(target_os = "macos"))]
fn poll_pasteboard(_last_count: Arc<AtomicI64>) -> Option<ClipboardEvent> {
    None
}
