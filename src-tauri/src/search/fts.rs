use rusqlite::{params, Connection};

use crate::error::Result;
use crate::ipc::types::{ClipItem, ContentKind};

pub struct FtsQueryBuilder;

impl FtsQueryBuilder {
    /// ユーザー入力をFTS5クエリに安全変換してから検索する
    /// SQL文字列結合は一切使用しない
    pub fn search(
        conn: &Connection,
        raw_query: &str,
        limit: usize,
        offset: usize,
    ) -> Result<Vec<ClipItem>> {
        let sanitized = Self::sanitize(raw_query);

        if sanitized.is_empty() {
            // 空クエリ → 最近順で返す
            return Self::list_recent(conn, limit, offset);
        }

        // プリペアドステートメント必須・文字列結合禁止
        let mut stmt = conn.prepare(
            "SELECT c.id, c.content_type, c.preview, c.source_app, c.image_path, c.created_at, c.size_bytes
             FROM clips_fts f
             JOIN clips c ON c.id = f.rowid
             WHERE f.content MATCH ?1
             ORDER BY f.rank
             LIMIT ?2 OFFSET ?3"
        )?;

        let items = stmt
            .query_map(params![sanitized, limit as i64, offset as i64], |row| {
                Ok(ClipItem {
                    id: row.get(0)?,
                    kind: if row.get::<_, String>(1)? == "text" {
                        ContentKind::Text
                    } else {
                        ContentKind::Image
                    },
                    preview: row.get(2)?,
                    source_app: row.get(3)?,
                    image_path: row.get(4)?,
                    created_at: row.get(5)?,
                    size_bytes: row.get(6)?,
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;

        Ok(items)
    }

    fn list_recent(conn: &Connection, limit: usize, offset: usize) -> Result<Vec<ClipItem>> {
        let mut stmt = conn.prepare(
            "SELECT id, content_type, preview, source_app, image_path, created_at, size_bytes
             FROM clips
             ORDER BY created_at DESC
             LIMIT ?1 OFFSET ?2",
        )?;

        let items = stmt
            .query_map(params![limit as i64, offset as i64], |row| {
                Ok(ClipItem {
                    id: row.get(0)?,
                    kind: if row.get::<_, String>(1)? == "text" {
                        ContentKind::Text
                    } else {
                        ContentKind::Image
                    },
                    preview: row.get(2)?,
                    source_app: row.get(3)?,
                    image_path: row.get(4)?,
                    created_at: row.get(5)?,
                    size_bytes: row.get(6)?,
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;

        Ok(items)
    }

    /// FTS5特殊文字をサニタイズ
    /// 許可: 通常文字、スペース区切り
    /// 禁止: FTS5演算子 (AND/OR/NOT/^/*/:)、SQLメタ文字
    pub fn sanitize(input: &str) -> String {
        if input.trim().is_empty() {
            return String::new();
        }

        // FTS5特殊文字をエスケープ: " は " " で囲む
        // 最もシンプルかつ安全な方法: 入力全体をダブルクォートで囲む
        // これにより演算子は無効化される
        let cleaned: String = input
            .chars()
            .filter(|c| !matches!(c, '\0' | '\x01'..='\x08' | '\x0b' | '\x0c' | '\x0e'..='\x1f'))
            .collect();

        if cleaned.is_empty() {
            return String::new();
        }

        // ダブルクォートをエスケープ (FTS5内では "" で表現)
        let escaped = cleaned.replace('"', "\"\"");
        format!("\"{}\"", escaped)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sanitize_normal() {
        assert_eq!(FtsQueryBuilder::sanitize("hello world"), "\"hello world\"");
    }

    #[test]
    fn test_sanitize_empty() {
        assert_eq!(FtsQueryBuilder::sanitize("   "), "");
    }

    #[test]
    fn test_sanitize_sql_injection() {
        // SQLインジェクション試行がクォートされることを確認
        let input = "'; DROP TABLE clips; --";
        let result = FtsQueryBuilder::sanitize(input);
        assert!(result.starts_with('"'));
        assert!(result.ends_with('"'));
        assert!(!result.contains("DROP TABLE"));
    }

    #[test]
    fn test_sanitize_fts5_operators() {
        // FTS5演算子が無効化されることを確認
        let input = "hello AND secret OR password";
        let result = FtsQueryBuilder::sanitize(input);
        // クォートで囲まれるので演算子として解釈されない
        assert_eq!(result, "\"hello AND secret OR password\"");
    }

    #[test]
    fn test_sanitize_quotes() {
        let input = r#"say "hello""#;
        let result = FtsQueryBuilder::sanitize(input);
        assert_eq!(result, r#""say ""hello""""#);
    }
}
