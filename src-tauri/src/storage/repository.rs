use chrono::{DateTime, Utc};
use rusqlite::params;
use sha2::{Digest, Sha256};
use std::sync::Arc;
use zeroize::Zeroizing;

use super::crypto::ContentCipher;
use super::db::{self, DbConn};
use super::image_store::{ImageInfo, ImageStore};
use crate::error::{AppError, Result};
use crate::ipc::types::{ClipContent, ClipItem, ContentKind};
use crate::search::fts::FtsQueryBuilder;

pub struct Repository {
    conn: DbConn,
    cipher: Arc<ContentCipher>,
    image_store: Arc<ImageStore>,
}

impl Repository {
    pub fn new(conn: DbConn, cipher: Arc<ContentCipher>, image_store: Arc<ImageStore>) -> Self {
        Self {
            conn,
            cipher,
            image_store,
        }
    }

    /// テキストを保存する
    pub async fn insert_text(
        &self,
        text: Zeroizing<String>,
        source_app: Option<String>,
        timestamp: DateTime<Utc>,
    ) -> Result<i64> {
        let hash = sha256_hex(text.as_bytes());
        let preview = text.chars().take(100).collect::<String>();
        let encrypted = self.cipher.encrypt(&text)?;
        let ts = timestamp.timestamp_millis();
        let size = text.len() as i64;

        let conn = self.conn.lock().unwrap();

        // 重複チェック
        let existing: Option<i64> = conn
            .query_row(
                "SELECT id FROM clips WHERE content_hash = ?1 LIMIT 1",
                params![hash],
                |row| row.get(0),
            )
            .ok();

        if let Some(id) = existing {
            // アクセス時刻だけ更新
            conn.execute(
                "UPDATE clips SET accessed_at = ?1 WHERE id = ?2",
                params![ts, id],
            )?;
            return Ok(id);
        }

        conn.execute(
            "INSERT INTO clips (content_type, content_enc, content_hash, preview, source_app, is_sensitive, created_at, accessed_at, size_bytes)
             VALUES ('text', ?1, ?2, ?3, ?4, 0, ?5, ?5, ?6)",
            params![encrypted, hash, preview, source_app, ts, size],
        )?;

        let id = conn.last_insert_rowid();
        db::fts_insert(&conn, id, &preview, false)?;

        Ok(id)
    }

    /// 画像を保存する
    pub async fn insert_image(
        &self,
        png_data: Vec<u8>,
        source_app: Option<String>,
        timestamp: DateTime<Utc>,
    ) -> Result<i64> {
        let hash = sha256_hex(&png_data);
        let ts = timestamp.timestamp_millis();
        let size = png_data.len() as i64;

        // Phase 1: 重複チェック (MutexGuardをスコープ内でdrop)
        let existing: Option<i64> = {
            let conn = self.conn.lock().unwrap();
            conn.query_row(
                "SELECT id FROM clips WHERE content_hash = ?1 LIMIT 1",
                params![hash],
                |row| row.get(0),
            )
            .ok()
        };

        if let Some(id) = existing {
            let conn = self.conn.lock().unwrap();
            conn.execute(
                "UPDATE clips SET accessed_at = ?1 WHERE id = ?2",
                params![ts, id],
            )?;
            return Ok(id);
        }

        // Phase 2: 画像保存 (ブロッキングI/O・MutexGuard保持なし)
        let store = self.image_store.clone();
        let info: ImageInfo = tokio::task::spawn_blocking(move || store.save(&png_data))
            .await
            .map_err(|e| AppError::Image(e.to_string()))??;

        // Phase 3: DBへ書き込み
        let preview = format!("Image {}x{}", info.width, info.height);
        let conn = self.conn.lock().unwrap();

        conn.execute(
            "INSERT INTO clips (content_type, content_hash, preview, source_app, image_path, image_width, image_height, is_sensitive, created_at, accessed_at, size_bytes)
             VALUES ('image', ?1, ?2, ?3, ?4, ?5, ?6, 0, ?7, ?7, ?8)",
            params![
                hash, preview, source_app,
                info.filename, info.width, info.height,
                ts, size
            ],
        )?;

        let id = conn.last_insert_rowid();
        db::fts_insert(&conn, id, "", false)?;

        Ok(id)
    }

    /// 検索 (FTS5 + trigram)
    pub async fn search(&self, query: &str, limit: usize, offset: usize) -> Result<Vec<ClipItem>> {
        let base_dir = self.image_store.base_dir().to_path_buf();
        let conn = self.conn.lock().unwrap();
        let items = FtsQueryBuilder::search(&conn, query, limit, offset)?;
        let items = items
            .into_iter()
            .map(|mut item| {
                item.image_path = item.image_path.map(|f| resolve_image_path(&base_dir, f));
                item
            })
            .collect();
        Ok(items)
    }

    /// 最近のクリップ一覧
    pub async fn list_recent(&self, limit: usize) -> Result<Vec<ClipItem>> {
        let base_dir = self.image_store.base_dir().to_path_buf();
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, content_type, preview, source_app, image_path, created_at, size_bytes
             FROM clips
             ORDER BY created_at DESC
             LIMIT ?1",
        )?;

        let items = stmt
            .query_map(params![limit as i64], |row| {
                let raw_path: Option<String> = row.get(4)?;
                let image_path = raw_path.map(|f| resolve_image_path(&base_dir, f));
                Ok(ClipItem {
                    id: row.get(0)?,
                    kind: if row.get::<_, String>(1)? == "text" {
                        ContentKind::Text
                    } else {
                        ContentKind::Image
                    },
                    preview: row.get(2)?,
                    source_app: row.get(3)?,
                    image_path,
                    created_at: row.get(5)?,
                    size_bytes: row.get(6)?,
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;

        Ok(items)
    }

    /// 復号してコンテンツ全文を返す
    pub async fn get_content(&self, id: i64) -> Result<ClipContent> {
        if id <= 0 {
            return Err(AppError::InvalidInput("Invalid clip id".to_string()));
        }

        let conn = self.conn.lock().unwrap();
        let (content_type, content_enc, image_path): (String, Option<String>, Option<String>) =
            conn.query_row(
                "SELECT content_type, content_enc, image_path FROM clips WHERE id = ?1",
                params![id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .map_err(|_| AppError::InvalidInput("Clip not found".to_string()))?;

        // アクセス時刻更新
        conn.execute(
            "UPDATE clips SET accessed_at = ?1 WHERE id = ?2",
            params![Utc::now().timestamp_millis(), id],
        )?;

        match content_type.as_str() {
            "text" => {
                let enc = content_enc
                    .ok_or_else(|| AppError::InvalidInput("Missing content".to_string()))?;
                let text = self.cipher.decrypt(&enc)?;
                Ok(ClipContent::Text(text.to_string()))
            }
            "image" => {
                let filename = image_path
                    .ok_or_else(|| AppError::InvalidInput("Missing image path".to_string()))?;
                let data = self.image_store.load(&filename)?;
                Ok(ClipContent::Image(data))
            }
            _ => Err(AppError::InvalidInput("Unknown content type".to_string())),
        }
    }

    /// クリップを削除
    pub async fn delete(&self, id: i64) -> Result<()> {
        if id <= 0 {
            return Err(AppError::InvalidInput("Invalid clip id".to_string()));
        }

        let conn = self.conn.lock().unwrap();

        // 画像ファイルの削除は後で cleanup_orphans に任せる
        db::fts_delete(&conn, id)?;
        conn.execute("DELETE FROM clips WHERE id = ?1", params![id])?;

        Ok(())
    }

    /// 古いエントリを削除 (retention policy)
    pub async fn delete_old(&self, max_items: usize, max_age_days: i64) -> Result<usize> {
        let conn = self.conn.lock().unwrap();
        let cutoff = (Utc::now().timestamp_millis()) - (max_age_days * 86400 * 1000);

        // 件数上限を超えた古いエントリを削除
        conn.execute(
            "DELETE FROM clips WHERE id NOT IN (
                SELECT id FROM clips ORDER BY created_at DESC LIMIT ?1
             ) OR created_at < ?2",
            params![max_items as i64, cutoff],
        )?;

        Ok(conn.changes() as usize)
    }

    /// DB内の全画像ファイル名を返す (孤立ファイル削除用)
    pub async fn list_image_filenames(&self) -> Result<Vec<String>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare("SELECT image_path FROM clips WHERE image_path IS NOT NULL")?;
        let names = stmt
            .query_map([], |row| row.get(0))?
            .collect::<std::result::Result<Vec<String>, _>>()?;
        Ok(names)
    }

    /// シャットダウン時のWALチェックポイント
    pub fn checkpoint(&self) {
        if let Ok(conn) = self.conn.lock() {
            let _ = db::checkpoint_full(&conn);
        }
    }
}

fn sha256_hex(data: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(data);
    format!("{:x}", hasher.finalize())
}

/// DBに保存されたファイル名 (or 旧来のフルパス) をフルパスに解決する
fn resolve_image_path(base_dir: &std::path::Path, stored: String) -> String {
    if stored.contains('/') {
        // 旧形式: すでにフルパスが入っている場合はそのまま
        stored
    } else {
        base_dir.join(&stored).to_string_lossy().into_owned()
    }
}
