use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ContentKind {
    Text,
    Image,
}

/// フロントエンドへ返すクリップの概要 (全文は含まない)
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClipItem {
    pub id: i64,
    pub kind: ContentKind,
    pub preview: String, // 先頭100文字 or "Image WxH"
    pub source_app: Option<String>,
    pub image_path: Option<String>, // サムネイル表示用
    pub created_at: i64,            // Unix timestamp (ms)
    pub size_bytes: i64,
}

/// コンテンツ全文 (ペースト時のみ取得)
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase", tag = "kind", content = "content")]
pub enum ClipContent {
    Text(String),
    Image(Vec<u8>), // PNG bytes (base64でシリアライズ)
}
