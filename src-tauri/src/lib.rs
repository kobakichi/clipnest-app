mod app_state;
mod clipboard;
mod error;
mod ipc;
mod lifecycle;
mod search;
mod settings;
mod storage;

use std::sync::atomic::{AtomicBool, AtomicI32, AtomicI64};
use std::sync::Arc;
use tauri::Manager;
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};
use tokio::sync::mpsc;

use app_state::AppState;
use clipboard::{
    detector::SensitivityDetector, monitor::ClipboardMonitor, processor::ClipboardProcessor,
};
use lifecycle::retention::start_retention_task;
use search::cache::SearchCache;
use settings::AppSettings;
use storage::{
    crypto::{ContentCipher, EncryptionKey},
    db,
    image_store::ImageStore,
    Repository,
};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    env_logger::init();

    tauri::Builder::default()
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let app_handle = app.handle().clone();

            tauri::async_runtime::block_on(async move { setup_app(app_handle).await })?;

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            ipc::commands::search_clips,
            ipc::commands::get_clip_content,
            ipc::commands::delete_clip,
            ipc::commands::list_recent,
            ipc::commands::set_monitoring,
            ipc::commands::hide_window,
            ipc::commands::paste_clip,
            ipc::commands::get_settings,
            ipc::commands::save_settings,
            ipc::commands::update_hotkey,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

async fn setup_app(app: tauri::AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    let data_dir = app.path().app_data_dir()?;
    std::fs::create_dir_all(&data_dir)?;

    let db_path = data_dir.join("clipnest.db");
    let images_dir = data_dir.join("images");
    let settings_path = data_dir.join("settings.json");

    let app_settings = Arc::new(std::sync::RwLock::new(AppSettings::load(&settings_path)));

    let conn = db::open(&db_path)?;

    let key = load_or_generate_key(&data_dir)?;
    let cipher = Arc::new(ContentCipher::new(&key));

    let image_store = Arc::new(ImageStore::new(images_dir)?);
    let repository = Arc::new(Repository::new(conn, cipher, image_store));
    let cache = Arc::new(SearchCache::new());
    let monitoring_enabled = Arc::new(AtomicBool::new(true));
    let previous_app_pid = Arc::new(AtomicI32::new(0));
    let previous_app_recorded_at = Arc::new(AtomicI64::new(0));

    app.manage(AppState {
        repository: repository.clone(),
        cache: cache.clone(),
        monitoring_enabled: monitoring_enabled.clone(),
        previous_app_pid: previous_app_pid.clone(),
        previous_app_recorded_at: previous_app_recorded_at.clone(),
        settings: app_settings.clone(),
        settings_path,
    });

    // クリップボード監視パイプライン
    let (tx, rx) = mpsc::channel(64);
    let _monitor = ClipboardMonitor::start(tx, 200);

    let detector = Arc::new(SensitivityDetector::new(vec![]));
    let processor = ClipboardProcessor::new(detector, repository.clone(), app.clone(), monitoring_enabled.clone());
    processor.run(rx);

    // Retention (自動削除)
    start_retention_task(repository.clone(), app_settings.clone());

    // 定期WALチェックポイント (5分毎)
    {
        let repo = repository.clone();
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(std::time::Duration::from_secs(300));
            loop {
                interval.tick().await;
                repo.checkpoint();
            }
        });
    }

    // グローバルホットキー (設定値から読み込み)
    let hotkey_str = app_settings.read().unwrap().hotkey.clone();
    let shortcut = hotkey_str
        .parse::<Shortcut>()
        .unwrap_or_else(|_| Shortcut::new(Some(Modifiers::SUPER | Modifiers::SHIFT), Code::KeyC));
    register_shortcut(&app, shortcut)?;

    // Accessibility 権限チェック (simulate_paste に必須)
    #[cfg(target_os = "macos")]
    check_accessibility();

    log::info!("Clipnest started. DB: {}", db_path.display());
    Ok(())
}

/// Accessibility 権限を確認し、なければシステムダイアログで要求する
#[cfg(target_os = "macos")]
fn check_accessibility() {
    use std::ffi::c_void;

    #[link(name = "ApplicationServices", kind = "framework")]
    extern "C" {
        fn AXIsProcessTrustedWithOptions(options: *const c_void) -> bool;
    }

    unsafe {
        use objc2::runtime::AnyObject;
        use objc2::{class, msg_send};

        // @{@"AXTrustedCheckOptionPrompt": @YES} — 権限がなければシステムダイアログを表示
        let key: *mut AnyObject = msg_send![
            class!(NSString),
            stringWithUTF8String: b"AXTrustedCheckOptionPrompt\0".as_ptr()
        ];
        let val: *mut AnyObject = msg_send![class!(NSNumber), numberWithBool: true];
        let dict: *mut AnyObject =
            msg_send![class!(NSDictionary), dictionaryWithObject: val forKey: key];

        let trusted = AXIsProcessTrustedWithOptions(dict as *const c_void);
        if !trusted {
            log::warn!("Accessibility permission not granted — showing system prompt");
        } else {
            log::info!("Accessibility permission granted");
        }
    }
}

/// グローバルショートカットを登録する (再登録時も同じ関数を使う)
pub(crate) fn register_shortcut(
    app: &tauri::AppHandle,
    shortcut: Shortcut,
) -> Result<(), Box<dyn std::error::Error>> {
    app.global_shortcut().on_shortcut(shortcut, |app, _shortcut, event| {
        if event.state != ShortcutState::Pressed { return; }
        if let Some(window) = app.get_webview_window("main") {
            if window.is_visible().unwrap_or(false) {
                let _ = window.hide();
            } else {
                #[cfg(target_os = "macos")]
                {
                    use objc2::runtime::AnyObject;
                    use objc2::{class, msg_send};
                    let pid: i32 = unsafe {
                        let ws: *mut AnyObject = msg_send![class!(NSWorkspace), sharedWorkspace];
                        let front: *mut AnyObject = msg_send![ws, frontmostApplication];
                        if front.is_null() { 0 } else { msg_send![front, processIdentifier] }
                    };
                    if let Some(state) = app.try_state::<AppState>() {
                        state.previous_app_pid.store(pid, std::sync::atomic::Ordering::Relaxed);
                        let now = std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .unwrap_or_default()
                            .as_secs() as i64;
                        state.previous_app_recorded_at.store(now, std::sync::atomic::Ordering::Relaxed);
                    }
                }
                // 1. まず NSApp をアクティブにする (これが先でないとキーウィンドウにならない)
                #[cfg(target_os = "macos")]
                unsafe {
                    use objc2::runtime::AnyObject;
                    use objc2::{class, msg_send};
                    let ns_app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
                    let _: () = msg_send![ns_app, activateIgnoringOtherApps: true];
                }
                // 2. ウィンドウを表示してキーウィンドウにする
                let _ = window.show();
                let _ = window.set_focus();
            }
        }
    })?;
    Ok(())
}

/// 暗号化キーをロードまたは生成する (パーミッション 0o600)
fn load_or_generate_key(
    data_dir: &std::path::Path,
) -> Result<EncryptionKey, Box<dyn std::error::Error>> {
    let key_path = data_dir.join(".key");

    if key_path.exists() {
        let bytes = std::fs::read(&key_path)?;
        Ok(EncryptionKey::from_bytes(bytes)?)
    } else {
        let key = EncryptionKey::generate();
        std::fs::write(&key_path, key.as_bytes())?;

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&key_path, std::fs::Permissions::from_mode(0o600))?;
        }

        Ok(key)
    }
}
