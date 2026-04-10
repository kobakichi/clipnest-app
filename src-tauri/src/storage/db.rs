use rusqlite::{params, Connection};
use std::path::Path;
use std::sync::{Arc, Mutex};

use crate::error::Result;

pub type DbConn = Arc<Mutex<Connection>>;

/// SQLite接続を開き、スキーマを初期化する
pub fn open(db_path: &Path) -> Result<DbConn> {
    let conn = Connection::open(db_path)?;

    // セキュリティ・パフォーマンス設定
    conn.execute_batch(
        "
        PRAGMA journal_mode=WAL;
        PRAGMA synchronous=NORMAL;
        PRAGMA foreign_keys=ON;
        PRAGMA secure_delete=ON;
        PRAGMA auto_vacuum=INCREMENTAL;
        PRAGMA page_size=4096;
        PRAGMA cache_size=-32000;
        PRAGMA temp_store=MEMORY;
    ",
    )?;

    migrate(&conn)?;

    Ok(Arc::new(Mutex::new(conn)))
}

fn migrate(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        "
        CREATE TABLE IF NOT EXISTS clips (
            id              INTEGER PRIMARY KEY AUTOINCREMENT,
            content_type    TEXT NOT NULL CHECK(content_type IN ('text', 'image')),
            content_enc     TEXT,           -- AES-256-GCM暗号化済みテキスト
            content_hash    TEXT NOT NULL,  -- SHA-256 (重複排除)
            preview         TEXT NOT NULL,  -- 先頭100文字 (平文・表示用)
            source_app      TEXT,
            image_path      TEXT,           -- SHA-256.png
            image_width     INTEGER,
            image_height    INTEGER,
            ocr_text        TEXT,           -- Vision.framework OCR結果
            is_sensitive    INTEGER NOT NULL DEFAULT 0,
            created_at      INTEGER NOT NULL,
            accessed_at     INTEGER NOT NULL,
            size_bytes      INTEGER NOT NULL DEFAULT 0
        ) STRICT;

        CREATE INDEX IF NOT EXISTS idx_clips_created_at
            ON clips(created_at DESC);

        CREATE INDEX IF NOT EXISTS idx_clips_hash
            ON clips(content_hash);

        -- FTS5: trigram (日本語・英語対応)
        CREATE VIRTUAL TABLE IF NOT EXISTS clips_fts USING fts5(
            content,
            content='',
            tokenize='trigram'
        );
    ",
    )?;

    Ok(())
}

/// FTS5インデックスにエントリを追加 (機密は空文字)
pub fn fts_insert(conn: &Connection, rowid: i64, text: &str, is_sensitive: bool) -> Result<()> {
    let indexed_text = if is_sensitive { "" } else { text };
    conn.execute(
        "INSERT INTO clips_fts(rowid, content) VALUES (?1, ?2)",
        params![rowid, indexed_text],
    )?;
    Ok(())
}

/// FTS5インデックスからエントリを削除
pub fn fts_delete(conn: &Connection, rowid: i64) -> Result<()> {
    conn.execute(
        "INSERT INTO clips_fts(clips_fts, rowid, content) VALUES ('delete', ?1, '')",
        params![rowid],
    )?;
    Ok(())
}

/// WALチェックポイント (シャットダウン時にFULL実行)
pub fn checkpoint_full(conn: &Connection) -> Result<()> {
    conn.execute_batch("PRAGMA wal_checkpoint(FULL);")?;
    Ok(())
}

/// WALチェックポイント (定期実行・ノンブロッキング)
pub fn checkpoint_passive(conn: &Connection) -> Result<()> {
    conn.execute_batch("PRAGMA wal_checkpoint(PASSIVE);")?;
    Ok(())
}
