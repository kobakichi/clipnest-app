use tauri::{AppHandle, State, WebviewWindow};
use tauri_plugin_global_shortcut::GlobalShortcutExt;

use crate::app_state::AppState;
use crate::error::AppError;
use crate::ipc::types::{ClipContent, ClipItem};
use crate::settings::AppSettings;

/// クリップボードに書き込む (NSPasteboard経由)
#[cfg(target_os = "macos")]
fn write_to_pasteboard(text: &str) {
    use objc2_app_kit::{NSPasteboard, NSPasteboardTypeString};
    use objc2_foundation::NSString;
    unsafe {
        let pb = NSPasteboard::generalPasteboard();
        pb.clearContents();
        let s = NSString::from_str(text);
        pb.setString_forType(&s, NSPasteboardTypeString);
    }
}

/// Accessibility権限があるか確認する
#[cfg(target_os = "macos")]
fn is_accessibility_trusted() -> bool {
    #[link(name = "ApplicationServices", kind = "framework")]
    extern "C" {
        fn AXIsProcessTrusted() -> bool;
    }
    unsafe { AXIsProcessTrusted() }
}

/// CGEventPostToPid で指定 PID に直接 Cmd+V を送る (Accessibility 権限が必要)
#[cfg(target_os = "macos")]
fn simulate_paste_to_pid(pid: i32) {
    use std::ffi::c_void;

    #[link(name = "CoreGraphics", kind = "framework")]
    extern "C" {
        fn CGEventSourceCreate(stateID: i32) -> *mut c_void;
        fn CGEventCreateKeyboardEvent(source: *mut c_void, virtualKey: u16, keyDown: bool) -> *mut c_void;
        fn CGEventSetFlags(event: *mut c_void, flags: u64);
        fn CGEventPostToPid(pid: i32, event: *mut c_void);
        fn CFRelease(cf: *const c_void);
    }

    const HID_STATE: i32 = 0;
    const CMD_FLAG: u64 = 0x00100000;

    unsafe {
        let source = CGEventSourceCreate(HID_STATE);
        if source.is_null() { return; }

        let down = CGEventCreateKeyboardEvent(source, 9, true);
        if !down.is_null() {
            CGEventSetFlags(down, CMD_FLAG);
            CGEventPostToPid(pid, down);
            CFRelease(down);
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
        let up = CGEventCreateKeyboardEvent(source, 9, false);
        if !up.is_null() {
            CGEventSetFlags(up, CMD_FLAG);
            CGEventPostToPid(pid, up);
            CFRelease(up);
        }
        CFRelease(source);
    }
}

/// PID が現在も生きているか確認する (NSRunningApplication で検証)
#[cfg(target_os = "macos")]
fn is_pid_alive(pid: i32) -> bool {
    use objc2::runtime::AnyObject;
    use objc2::{class, msg_send};
    unsafe {
        let app: *mut AnyObject = msg_send![
            class!(NSRunningApplication),
            runningApplicationWithProcessIdentifier: pid
        ];
        !app.is_null()
    }
}

/// PIDで指定したアプリをフォアグラウンドにする
#[cfg(target_os = "macos")]
fn activate_app_by_pid(pid: i32) {
    use objc2::runtime::AnyObject;
    use objc2::{class, msg_send};
    unsafe {
        let target: *mut AnyObject = msg_send![
            class!(NSRunningApplication),
            runningApplicationWithProcessIdentifier: pid
        ];
        if target.is_null() {
            log::warn!("activate_app_by_pid: no app found for pid={}", pid);
            return;
        }
        // NSApplicationActivateIgnoringOtherApps = 1 << 1 = 2
        let _: bool = msg_send![target, activateWithOptions: 2u64];
    }
}

const MAX_LIMIT: usize = 100;

/// クリップ一覧・検索
#[tauri::command]
pub async fn search_clips(
    query: String,
    limit: usize,
    offset: usize,
    state: State<'_, AppState>,
) -> Result<Vec<ClipItem>, AppError> {
    let limit = limit.min(MAX_LIMIT);

    // キャッシュ確認
    let cache_key = format!("{}:{}:{}", query, limit, offset);
    if let Some(cached) = state.cache.get(&cache_key) {
        return Ok(cached);
    }

    let results = state.repository.search(&query, limit, offset).await?;
    state.cache.set(cache_key, results.clone());
    Ok(results)
}

/// コンテンツ全文取得 (ペースト時)
#[tauri::command]
pub async fn get_clip_content(
    id: i64,
    state: State<'_, AppState>,
) -> Result<ClipContent, AppError> {
    if id <= 0 {
        return Err(AppError::InvalidInput("Invalid id".to_string()));
    }
    state.repository.get_content(id).await
}

/// クリップ削除
#[tauri::command]
pub async fn delete_clip(id: i64, state: State<'_, AppState>) -> Result<(), AppError> {
    if id <= 0 {
        return Err(AppError::InvalidInput("Invalid id".to_string()));
    }
    state.repository.delete(id).await?;
    state.cache.invalidate();
    Ok(())
}

/// 最近のクリップ取得
#[tauri::command]
pub async fn list_recent(
    limit: usize,
    state: State<'_, AppState>,
) -> Result<Vec<ClipItem>, AppError> {
    let limit = limit.min(MAX_LIMIT);
    state.repository.list_recent(limit).await
}

/// クリップボード監視の一時停止/再開
#[tauri::command]
pub async fn set_monitoring(enabled: bool, state: State<'_, AppState>) -> Result<(), AppError> {
    state
        .monitoring_enabled
        .store(enabled, std::sync::atomic::Ordering::Relaxed);
    Ok(())
}

/// ウィンドウを隠す (ペースト後に呼ぶ)
#[tauri::command]
pub async fn hide_window(window: WebviewWindow) -> Result<(), AppError> {
    window
        .hide()
        .map_err(|e| AppError::InvalidInput(e.to_string()))
}

/// クリップボードに書き込み → ウィンドウを隠す → 前のアプリをアクティブ → Cmd+V を送る
#[tauri::command]
pub async fn paste_clip(
    id: i64,
    window: WebviewWindow,
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<(), AppError> {
    if id <= 0 {
        return Err(AppError::InvalidInput("Invalid id".to_string()));
    }
    let content = state.repository.get_content(id).await?;

    let monitoring_enabled = state.monitoring_enabled.clone();
    let prev_pid = state.previous_app_pid.load(std::sync::atomic::Ordering::Relaxed);
    let prev_recorded_at = state.previous_app_recorded_at.load(std::sync::atomic::Ordering::Relaxed);

    #[cfg(target_os = "macos")]
    {
        // ペースト用書き込みが重複保存されないよう監視を一時停止
        monitoring_enabled.store(false, std::sync::atomic::Ordering::Relaxed);
        if let ClipContent::Text(text) = &content {
            write_to_pasteboard(text);
        }
    }

    window
        .hide()
        .map_err(|e| AppError::InvalidInput(e.to_string()))?;

    #[cfg(target_os = "macos")]
    {
        // PID 検証: 記録から 30 秒以内かつ有効な PID のみ使用
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs() as i64;
        let pid_age_secs = now.saturating_sub(prev_recorded_at);
        let valid_pid = prev_pid > 0 && pid_age_secs <= 30 && is_pid_alive(prev_pid);

        log::debug!("paste_clip: prev_pid={} age={}s valid={}", prev_pid, pid_age_secs, valid_pid);

        // window.hide() がメインスレッドで処理されるのを待つ
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;

        // 前アプリをアクティブ化 (視覚的フィードバック用)
        let _ = app.run_on_main_thread(move || {
            if valid_pid {
                activate_app_by_pid(prev_pid);
            }
        });

        // アクティベーション開始を待ってから PID 直送で Cmd+V
        tokio::time::sleep(std::time::Duration::from_millis(150)).await;

        let monitoring_enabled_clone = monitoring_enabled.clone();
        tokio::task::spawn_blocking(move || {
            if valid_pid {
                // フロントモスト不問で直接ターゲット PID に送る
                simulate_paste_to_pid(prev_pid);
            }
            std::thread::sleep(std::time::Duration::from_millis(500));
            monitoring_enabled_clone.store(true, std::sync::atomic::Ordering::Relaxed);
        });
    }

    Ok(())
}

#[tauri::command]
pub async fn get_settings(state: State<'_, AppState>) -> Result<AppSettings, AppError> {
    Ok(state.settings.read().unwrap().clone())
}

#[tauri::command]
pub async fn save_settings(
    settings: AppSettings,
    state: State<'_, AppState>,
) -> Result<(), AppError> {
    settings
        .save(&state.settings_path)
        .map_err(|e| AppError::InvalidInput(e.to_string()))?;
    *state.settings.write().unwrap() = settings;
    Ok(())
}

/// ホットキーをランタイムで差し替える
#[tauri::command]
pub async fn update_hotkey(
    hotkey: String,
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<(), AppError> {
    // 旧ショートカットを解除
    let old_hotkey = state.settings.read().unwrap().hotkey.clone();
    if let Ok(old) = old_hotkey.parse::<tauri_plugin_global_shortcut::Shortcut>() {
        let _ = app.global_shortcut().unregister(old);
    }

    // 新ショートカットをパース & 登録
    let new_shortcut = hotkey
        .parse::<tauri_plugin_global_shortcut::Shortcut>()
        .map_err(|e| AppError::InvalidInput(format!("Invalid hotkey \"{hotkey}\": {e}")))?;

    crate::register_shortcut(&app, new_shortcut)
        .map_err(|e| AppError::InvalidInput(e.to_string()))?;

    // 設定を保存
    let mut settings = state.settings.write().unwrap();
    settings.hotkey = hotkey;
    settings
        .save(&state.settings_path)
        .map_err(|e| AppError::InvalidInput(e.to_string()))?;

    Ok(())
}
